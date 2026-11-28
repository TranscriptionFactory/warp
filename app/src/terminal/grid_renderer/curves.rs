//! Procedural geometry for rounded box-drawing corners, box-drawing diagonals,
//! and thin powerline arrows.

use smallvec::SmallVec;
use warpui::geometry::rect::RectF;
use warpui::geometry::vector::{vec2f, Vector2F};

use super::box_drawing::{band, StrokeMetrics};

/// The largest cell area, in device pixels, whose strokes are rasterized.
const MAX_RASTER_PIXELS: usize = 1 << 16;

/// A corner of a rect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// A rounded box-drawing corner (U+256D..=U+2570) drawn as a rect whose two
/// sides meeting at `corner` carry a `thickness` border and whose `corner` is
/// rounded by `radius`. Each bordered side runs from the arc to the cell edge
/// on the same band as the matching straight light box-drawing line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RoundedCorner {
    pub(super) bounds: RectF,
    pub(super) corner: Corner,
    pub(super) radius: f32,
    pub(super) thickness: f32,
}

/// Returns the cell-local device-pixel geometry of a rounded corner in a cell
/// of `width` x `height` device pixels, or `None` for any other character or
/// a degenerate cell.
///
/// Geometry adapted from Herdr (Apache-2.0), src/sprites.rs: straight arms from
/// the cell edges joined by one arc.
pub(super) fn rounded_corner(
    c: char,
    width: f32,
    height: f32,
    metrics: StrokeMetrics,
) -> Option<RoundedCorner> {
    let corner = match c {
        '╭' => Corner::TopLeft,
        '╮' => Corner::TopRight,
        '╯' => Corner::BottomRight,
        '╰' => Corner::BottomLeft,
        _ => return None,
    };
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let (x_low, x_high) = band(width / 2.0, metrics.light);
    let (y_low, y_high) = band(height / 2.0, metrics.light);
    let (x0, x1) = match corner {
        Corner::TopLeft | Corner::BottomLeft => (x_low.max(0.0), width),
        Corner::TopRight | Corner::BottomRight => (0.0, x_high.min(width)),
    };
    let (y0, y1) = match corner {
        Corner::TopLeft | Corner::TopRight => (y_low.max(0.0), height),
        Corner::BottomLeft | Corner::BottomRight => (0.0, y_high.min(height)),
    };
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (rect_width, rect_height) = (x1 - x0, y1 - y0);
    Some(RoundedCorner {
        bounds: RectF::new(vec2f(x0, y0), vec2f(rect_width, rect_height)),
        corner,
        // The rect renderer picks a corner's radius by the quadrant of the
        // rect, so the arc fits within half of each rect dimension.
        radius: rect_width.min(rect_height) / 2.0,
        thickness: metrics.light.min(rect_width).min(rect_height),
    })
}

/// Returns the antialiased strokes of a box-drawing diagonal (U+2571..=U+2573)
/// or thin powerline arrow (U+E0B1, U+E0B3) in a cell of `width` x `height`
/// device pixels, or `None` for any other character.
///
/// The strokes are `metrics.light` thick and come back as disjoint cell-local
/// one-pixel-tall row runs, each paired with its coverage (255 is opaque).
/// Diagonals run corner to corner so diagonally adjacent cells join.
pub(super) fn stroke_runs(
    c: char,
    width: f32,
    height: f32,
    metrics: StrokeMetrics,
) -> Option<Vec<(RectF, u8)>> {
    let light = metrics.light;
    let (top_left, top_right) = (vec2f(0.0, 0.0), vec2f(width, 0.0));
    let (bottom_left, bottom_right) = (vec2f(0.0, height), vec2f(width, height));
    // Ends on the cell boundary extend past it so the stroke keeps its full
    // thickness up to the edge instead of ending in a cap inside the cell.
    let diagonal =
        |from: Vector2F, to: Vector2F| (extend(to, from, light), extend(from, to, light));
    let chevron = |tip: Vector2F, end: Vector2F| (tip, extend(tip, end, light));
    let segments: SmallVec<[(Vector2F, Vector2F); 2]> = match c {
        '╱' => SmallVec::from_elem(diagonal(bottom_left, top_right), 1),
        '╲' => SmallVec::from_elem(diagonal(top_left, bottom_right), 1),
        '╳' => SmallVec::from_buf([
            diagonal(bottom_left, top_right),
            diagonal(top_left, bottom_right),
        ]),
        // Stroked chevrons, following Herdr's thin powerline arrows.
        '\u{e0b1}' => {
            let tip = vec2f(width, height / 2.0);
            SmallVec::from_buf([chevron(tip, top_left), chevron(tip, bottom_left)])
        }
        '\u{e0b3}' => {
            let tip = vec2f(0.0, height / 2.0);
            SmallVec::from_buf([chevron(tip, top_right), chevron(tip, bottom_right)])
        }
        _ => return None,
    };
    Some(rasterize(width, height, light, &segments))
}

/// Returns `to` moved `by` further along the direction from `from` to `to`.
fn extend(from: Vector2F, to: Vector2F, by: f32) -> Vector2F {
    let direction = to - from;
    let length = direction.x().hypot(direction.y());
    if length > 0.0 {
        to + direction * (by / length)
    } else {
        to
    }
}

/// Returns the distance from `point` to the segment from `a` to `b`.
fn segment_distance(point: Vector2F, a: Vector2F, b: Vector2F) -> f32 {
    let along = b - a;
    let offset = point - a;
    let length_squared = along.x() * along.x() + along.y() * along.y();
    let t = if length_squared > 0.0 {
        ((offset.x() * along.x() + offset.y() * along.y()) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let nearest = offset - along * t;
    nearest.x().hypot(nearest.y())
}

/// Rasterizes `thickness`-wide strokes along `segments` into row runs of equal
/// coverage. Each pixel's coverage comes from the distance between its center
/// and the nearest segment, so overlapping strokes are covered once.
fn rasterize(
    width: f32,
    height: f32,
    thickness: f32,
    segments: &[(Vector2F, Vector2F)],
) -> Vec<(RectF, u8)> {
    let mut runs = Vec::new();
    let columns = width.max(0.0) as usize;
    let rows = height.max(0.0) as usize;
    if columns.saturating_mul(rows) > MAX_RASTER_PIXELS {
        return runs;
    }
    let reach = thickness / 2.0 + 0.5;
    for row in 0..rows {
        let y = row as f32;
        let mut start = 0;
        let mut current = 0u8;
        for column in 0..=columns {
            let coverage = if column < columns {
                let center = vec2f(column as f32 + 0.5, y + 0.5);
                let distance = segments
                    .iter()
                    .map(|&(a, b)| segment_distance(center, a, b))
                    .fold(f32::INFINITY, f32::min);
                ((reach - distance).clamp(0.0, 1.0) * 255.0).round() as u8
            } else {
                0
            };
            if coverage != current {
                if current > 0 {
                    runs.push((
                        RectF::new(vec2f(start as f32, y), vec2f((column - start) as f32, 1.0)),
                        current,
                    ));
                }
                start = column;
                current = coverage;
            }
        }
    }
    runs
}

#[cfg(test)]
#[path = "curves_tests.rs"]
mod tests;
