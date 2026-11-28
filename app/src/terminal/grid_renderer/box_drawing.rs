//! Procedural geometry for supported Unicode box-drawing glyphs.

use smallvec::SmallVec;
use warpui::geometry::rect::RectF;
use warpui::geometry::vector::vec2f;

/// Weight of a box-drawing stroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Weight {
    Light,
    Heavy,
    /// Two parallel light strokes separated by a light-width gap.
    Double,
}

/// The optional weighted arms of a box-drawing glyph.
#[derive(Debug, Clone, Copy, Default)]
struct Edges {
    up: Option<Weight>,
    down: Option<Weight>,
    left: Option<Weight>,
    right: Option<Weight>,
}

impl Edges {
    /// Creates box-drawing edge geometry.
    const fn new(
        up: Option<Weight>,
        down: Option<Weight>,
        left: Option<Weight>,
        right: Option<Weight>,
    ) -> Self {
        Self {
            up,
            down,
            left,
            right,
        }
    }

    /// Returns whether the glyph has a vertical arm.
    fn has_vertical(&self) -> bool {
        self.up.is_some() || self.down.is_some()
    }

    /// Returns whether the glyph has a horizontal arm.
    fn has_horizontal(&self) -> bool {
        self.left.is_some() || self.right.is_some()
    }

    /// Returns the heavier vertical-arm weight.
    fn vertical_weight(&self) -> Weight {
        heavier(self.up, self.down)
    }

    /// Returns the heavier horizontal-arm weight.
    fn horizontal_weight(&self) -> Weight {
        heavier(self.left, self.right)
    }

    /// Returns whether any arm is double.
    fn has_double(&self) -> bool {
        [self.up, self.down, self.left, self.right].contains(&Some(Weight::Double))
    }
}

const L: Option<Weight> = Some(Weight::Light);
const H: Option<Weight> = Some(Weight::Heavy);
const D: Option<Weight> = Some(Weight::Double);
const N: Option<Weight> = None;

/// Stroke thicknesses derived from a box-drawing cell's nominal device-pixel size.
#[derive(Debug, Clone, Copy)]
pub(super) struct StrokeMetrics {
    pub(super) light: f32,
    heavy: f32,
}

impl StrokeMetrics {
    /// Computes stable light and heavy stroke thicknesses.
    pub(super) fn new(cell_width: f32, cell_height: f32) -> Self {
        let light = (cell_width.min(cell_height) / 8.0).round().max(1.0);
        Self {
            light,
            heavy: (light * 2.0).max(light + 1.0),
        }
    }

    /// Returns the thickness for a box-drawing weight.
    fn thickness(self, weight: Weight) -> f32 {
        match weight {
            Weight::Light | Weight::Double => self.light,
            Weight::Heavy => self.heavy,
        }
    }
}

/// Returns the heavier of two optional weights.
fn heavier(a: Option<Weight>, b: Option<Weight>) -> Weight {
    if a == Some(Weight::Heavy) || b == Some(Weight::Heavy) {
        Weight::Heavy
    } else {
        Weight::Light
    }
}

/// Returns whether `c` has supported procedural box-drawing geometry.
pub(super) fn is_supported(c: char) -> bool {
    edges(c).is_some() || dashes(c).is_some()
}

/// Computes non-overlapping, cell-local rectangles for a box-drawing glyph.
pub(super) fn rects(
    c: char,
    cell_width: f32,
    cell_height: f32,
    metrics: StrokeMetrics,
) -> SmallVec<[RectF; 8]> {
    let mut rects = SmallVec::new();
    if cell_width <= 0.0 || cell_height <= 0.0 {
        return rects;
    }

    if let Some((count, weight, horizontal)) = dashes(c) {
        push_dash_rects(
            &mut rects,
            count,
            weight,
            horizontal,
            cell_width,
            cell_height,
            metrics,
        );
    } else if let Some(edges) = edges(c) {
        push_line_rects(&mut rects, edges, cell_width, cell_height, metrics);
    }

    debug_assert!(
        !rects_overlap(&rects),
        "box drawing produced overlapping rects for {c:?}"
    );
    rects
}

/// Pushes a non-degenerate cell-local rectangle.
fn push_rect(rects: &mut SmallVec<[RectF; 8]>, x0: f32, y0: f32, x1: f32, y1: f32) {
    if x1 > x0 && y1 > y0 {
        rects.push(RectF::new(vec2f(x0, y0), vec2f(x1 - x0, y1 - y0)));
    }
}

/// Returns a centered device-pixel-aligned band.
pub(super) fn band(center: f32, thickness: f32) -> (f32, f32) {
    let low = (center - thickness / 2.0).round();
    (low, low + thickness)
}

/// Draws a straight glyph whose two opposing arms have different weights.
fn push_straight_transition_rects(
    rects: &mut SmallVec<[RectF; 8]>,
    edges: Edges,
    width: f32,
    height: f32,
    metrics: StrokeMetrics,
) -> bool {
    if !edges.has_horizontal() {
        if let (Some(up), Some(down)) = (edges.up, edges.down) {
            if up != down {
                let center_x = width / 2.0;
                let split_y = (height / 2.0).round();
                let (up_low, up_high) = band(center_x, metrics.thickness(up));
                let (down_low, down_high) = band(center_x, metrics.thickness(down));
                push_rect(rects, up_low.max(0.0), 0.0, up_high.min(width), split_y);
                push_rect(
                    rects,
                    down_low.max(0.0),
                    split_y,
                    down_high.min(width),
                    height,
                );
                return true;
            }
        }
    }

    if !edges.has_vertical() {
        if let (Some(left), Some(right)) = (edges.left, edges.right) {
            if left != right {
                let center_y = height / 2.0;
                let split_x = (width / 2.0).round();
                let (left_low, left_high) = band(center_y, metrics.thickness(left));
                let (right_low, right_high) = band(center_y, metrics.thickness(right));
                push_rect(rects, 0.0, left_low, split_x, left_high);
                push_rect(rects, split_x, right_low, width, right_high);
                return true;
            }
        }
    }

    false
}

/// Appends the disjoint rectangles making up a box-drawing glyph.
fn push_line_rects(
    rects: &mut SmallVec<[RectF; 8]>,
    edges: Edges,
    width: f32,
    height: f32,
    metrics: StrokeMetrics,
) {
    if edges.has_double() {
        push_double_line_rects(rects, edges, width, height, metrics);
        return;
    }
    if push_straight_transition_rects(rects, edges, width, height, metrics) {
        return;
    }
    let center_x = width / 2.0;
    let center_y = height / 2.0;

    if edges.has_vertical() {
        let (vertical_low, vertical_high) =
            band(center_x, metrics.thickness(edges.vertical_weight()));
        let (horizontal_low, horizontal_high) =
            band(center_y, metrics.thickness(edges.horizontal_weight()));
        let top = if edges.up.is_some() {
            0.0
        } else {
            horizontal_low
        };
        let bottom = if edges.down.is_some() {
            height
        } else {
            horizontal_high
        };
        match (edges.up, edges.down) {
            // Opposing vertical arms of different weights meet in a junction
            // block as wide as the heavier arm.
            (Some(up), Some(down)) if up != down => {
                let (up_low, up_high) = band(center_x, metrics.thickness(up));
                let (down_low, down_high) = band(center_x, metrics.thickness(down));
                push_rect(
                    rects,
                    up_low.max(0.0),
                    0.0,
                    up_high.min(width),
                    horizontal_low,
                );
                push_rect(
                    rects,
                    vertical_low.max(0.0),
                    horizontal_low,
                    vertical_high.min(width),
                    horizontal_high,
                );
                push_rect(
                    rects,
                    down_low.max(0.0),
                    horizontal_high,
                    down_high.min(width),
                    height,
                );
            }
            _ => push_rect(
                rects,
                vertical_low.max(0.0),
                top,
                vertical_high.min(width),
                bottom,
            ),
        }

        // Keep horizontal arms outside the vertical band so translucent colors
        // are not composited twice at junctions.
        if let Some(left) = edges.left {
            let (left_low, left_high) = band(center_y, metrics.thickness(left));
            push_rect(rects, 0.0, left_low, vertical_low, left_high);
        }
        if let Some(right) = edges.right {
            let (right_low, right_high) = band(center_y, metrics.thickness(right));
            push_rect(rects, vertical_high, right_low, width, right_high);
        }
    } else if edges.has_horizontal() {
        let line_thickness = metrics.thickness(edges.horizontal_weight());
        let (horizontal_low, horizontal_high) = band(center_y, line_thickness);
        let (center_low, center_high) = band(center_x, line_thickness);
        let left = if edges.left.is_some() {
            0.0
        } else {
            center_low
        };
        let right = if edges.right.is_some() {
            width
        } else {
            center_high
        };
        push_rect(
            rects,
            left,
            horizontal_low,
            right.min(width),
            horizontal_high,
        );
    }
}

/// Returns the band covered by a crossing line of `weight` centered at `center`.
fn span(center: f32, weight: Weight, metrics: StrokeMetrics) -> (f32, f32) {
    match weight {
        Weight::Double => (
            band(center - metrics.light, metrics.light).0,
            band(center + metrics.light, metrics.light).1,
        ),
        weight => band(center, metrics.thickness(weight)),
    }
}

/// A stroke's band paired with the crossing arm on its side, if any.
type Stroke = ((f32, f32), Option<Weight>);

/// Returns the bands of the one or two parallel strokes along an axis of
/// `weight`, each paired with the crossing arm on that stroke's side when the
/// stroke is one half of a double line.
fn strokes(
    center: f32,
    weight: Weight,
    low_side: Option<Weight>,
    high_side: Option<Weight>,
    metrics: StrokeMetrics,
) -> SmallVec<[Stroke; 2]> {
    let light = metrics.light;
    match weight {
        Weight::Double => SmallVec::from_buf([
            (band(center - light, light), low_side),
            (band(center + light, light), high_side),
        ]),
        weight => SmallVec::from_elem((band(center, metrics.thickness(weight)), None), 1),
    }
}

/// Returns where a stroke's arm toward 0 ends and where its arm toward the far
/// cell edge starts.
///
/// One half of a double line stops short of the center at a double crossing on
/// its side, leaving the inner corner open; otherwise a stroke reaches across
/// the whole crossing line so the junction closes.
fn arm_limits(
    own_side: Option<Weight>,
    crossing: Option<Weight>,
    center: f32,
    metrics: StrokeMetrics,
) -> (f32, f32) {
    if own_side == Some(Weight::Double) {
        let light = metrics.light;
        return (band(center - light, light).1, band(center + light, light).0);
    }
    match crossing {
        Some(weight) => {
            let (low, high) = span(center, weight, metrics);
            (high, low)
        }
        None => (center.round(), center.round()),
    }
}

/// Appends the rectangles of a glyph with at least one double arm.
///
/// Vertical strokes are drawn whole and horizontal strokes are cut around them,
/// so the rectangles stay disjoint.
fn push_double_line_rects(
    rects: &mut SmallVec<[RectF; 8]>,
    edges: Edges,
    width: f32,
    height: f32,
    metrics: StrokeMetrics,
) {
    let center_x = width / 2.0;
    let center_y = height / 2.0;
    let vertical = edges.up.or(edges.down);
    let horizontal = edges.left.or(edges.right);

    if let Some(weight) = vertical {
        for ((low, high), own_side) in strokes(center_x, weight, edges.left, edges.right, metrics) {
            let (low, high) = (low.max(0.0), high.min(width));
            let (up_end, down_start) = arm_limits(own_side, horizontal, center_y, metrics);
            match (edges.up.is_some(), edges.down.is_some()) {
                (true, true) if up_end >= down_start => push_rect(rects, low, 0.0, high, height),
                (up, down) => {
                    if up {
                        push_rect(rects, low, 0.0, high, up_end);
                    }
                    if down {
                        push_rect(rects, low, down_start, high, height);
                    }
                }
            }
        }
    }

    let Some(weight) = horizontal else {
        return;
    };
    let verticals: SmallVec<[RectF; 4]> = rects.iter().copied().collect();
    for ((low, high), own_side) in strokes(center_y, weight, edges.up, edges.down, metrics) {
        let (low, high) = (low.max(0.0), high.min(height));
        let (left_end, right_start) = arm_limits(own_side, vertical, center_x, metrics);
        let mut push_cut = |x0: f32, x1: f32| {
            let mut cuts: SmallVec<[(f32, f32); 4]> = verticals
                .iter()
                .filter(|rect| {
                    rect.origin().x() < x1
                        && rect.origin().x() + rect.width() > x0
                        && rect.origin().y() < high
                        && rect.origin().y() + rect.height() > low
                })
                .map(|rect| (rect.origin().x(), rect.origin().x() + rect.width()))
                .collect();
            cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut at = x0;
            for (cut_low, cut_high) in cuts {
                push_rect(rects, at, low, cut_low, high);
                at = at.max(cut_high);
            }
            push_rect(rects, at, low, x1, high);
        };
        match (edges.left.is_some(), edges.right.is_some()) {
            (true, true) if left_end >= right_start => push_cut(0.0, width),
            (left, right) => {
                if left {
                    push_cut(0.0, left_end);
                }
                if right {
                    push_cut(right_start, width);
                }
            }
        }
    }
}

/// Appends evenly spaced dashes with half a gap at each cell end, so a run of
/// dashed cells reads as one evenly dashed line.
fn push_dash_rects(
    rects: &mut SmallVec<[RectF; 8]>,
    count: u8,
    weight: Weight,
    horizontal: bool,
    width: f32,
    height: f32,
    metrics: StrokeMetrics,
) {
    let (length, center) = if horizontal {
        (width, height / 2.0)
    } else {
        (height, width / 2.0)
    };
    let (low, high) = band(center, metrics.thickness(weight));
    let count_f = f32::from(count);
    let gap = (length / (2.0 * count_f))
        .min(metrics.light.max(4.0))
        .floor()
        .max(1.0);
    let period = length / count_f;
    for index in 0..count {
        let start = (f32::from(index) * period + gap / 2.0).round();
        let end = (f32::from(index + 1) * period - gap / 2.0).round();
        if horizontal {
            push_rect(rects, start, low, end, high);
        } else {
            push_rect(rects, low.max(0.0), start, high.min(width), end);
        }
    }
}

/// Returns the dash count, weight, and orientation (horizontal when true) of a
/// dashed box-drawing glyph. Table adapted from Herdr (Apache-2.0), src/sprites.rs.
fn dashes(c: char) -> Option<(u8, Weight, bool)> {
    Some(match c {
        '┄' => (3, Weight::Light, true),
        '┅' => (3, Weight::Heavy, true),
        '┆' => (3, Weight::Light, false),
        '┇' => (3, Weight::Heavy, false),
        '┈' => (4, Weight::Light, true),
        '┉' => (4, Weight::Heavy, true),
        '┊' => (4, Weight::Light, false),
        '┋' => (4, Weight::Heavy, false),
        '╌' => (2, Weight::Light, true),
        '╍' => (2, Weight::Heavy, true),
        '╎' => (2, Weight::Light, false),
        '╏' => (2, Weight::Heavy, false),
        _ => return None,
    })
}

/// Returns the arms for a supported solid box-drawing glyph.
///
/// Arm table adapted from Herdr (Apache-2.0), src/sprites.rs.
fn edges(c: char) -> Option<Edges> {
    let edge = |up, down, left, right| Some(Edges::new(up, down, left, right));
    match c as u32 {
        // Horizontals and verticals.
        0x2500 => edge(N, N, L, L), // ─
        0x2501 => edge(N, N, H, H), // ━
        0x2502 => edge(L, L, N, N), // │
        0x2503 => edge(H, H, N, N), // ┃
        // Corners, including mixed weights.
        0x250C => edge(N, L, N, L), // ┌
        0x250D => edge(N, L, N, H), // ┍
        0x250E => edge(N, H, N, L), // ┎
        0x250F => edge(N, H, N, H), // ┏
        0x2510 => edge(N, L, L, N), // ┐
        0x2511 => edge(N, L, H, N), // ┑
        0x2512 => edge(N, H, L, N), // ┒
        0x2513 => edge(N, H, H, N), // ┓
        0x2514 => edge(L, N, N, L), // └
        0x2515 => edge(L, N, N, H), // ┕
        0x2516 => edge(H, N, N, L), // ┖
        0x2517 => edge(H, N, N, H), // ┗
        0x2518 => edge(L, N, L, N), // ┘
        0x2519 => edge(L, N, H, N), // ┙
        0x251A => edge(H, N, L, N), // ┚
        0x251B => edge(H, N, H, N), // ┛
        // Tees and crosses, including mixed weights.
        0x251C => edge(L, L, N, L), // ├
        0x251D => edge(L, L, N, H), // ┝
        0x251E => edge(H, L, N, L), // ┞
        0x251F => edge(L, H, N, L), // ┟
        0x2520 => edge(H, H, N, L), // ┠
        0x2521 => edge(H, L, N, H), // ┡
        0x2522 => edge(L, H, N, H), // ┢
        0x2523 => edge(H, H, N, H), // ┣
        0x2524 => edge(L, L, L, N), // ┤
        0x2525 => edge(L, L, H, N), // ┥
        0x2526 => edge(H, L, L, N), // ┦
        0x2527 => edge(L, H, L, N), // ┧
        0x2528 => edge(H, H, L, N), // ┨
        0x2529 => edge(H, L, H, N), // ┩
        0x252A => edge(L, H, H, N), // ┪
        0x252B => edge(H, H, H, N), // ┫
        0x252C => edge(N, L, L, L), // ┬
        0x252D => edge(N, L, H, L), // ┭
        0x252E => edge(N, L, L, H), // ┮
        0x252F => edge(N, L, H, H), // ┯
        0x2530 => edge(N, H, L, L), // ┰
        0x2531 => edge(N, H, H, L), // ┱
        0x2532 => edge(N, H, L, H), // ┲
        0x2533 => edge(N, H, H, H), // ┳
        0x2534 => edge(L, N, L, L), // ┴
        0x2535 => edge(L, N, H, L), // ┵
        0x2536 => edge(L, N, L, H), // ┶
        0x2537 => edge(L, N, H, H), // ┷
        0x2538 => edge(H, N, L, L), // ┸
        0x2539 => edge(H, N, H, L), // ┹
        0x253A => edge(H, N, L, H), // ┺
        0x253B => edge(H, N, H, H), // ┻
        0x253C => edge(L, L, L, L), // ┼
        0x253D => edge(L, L, H, L), // ┽
        0x253E => edge(L, L, L, H), // ┾
        0x253F => edge(L, L, H, H), // ┿
        0x2540 => edge(H, L, L, L), // ╀
        0x2541 => edge(L, H, L, L), // ╁
        0x2542 => edge(H, H, L, L), // ╂
        0x2543 => edge(H, L, H, L), // ╃
        0x2544 => edge(H, L, L, H), // ╄
        0x2545 => edge(L, H, H, L), // ╅
        0x2546 => edge(L, H, L, H), // ╆
        0x2547 => edge(H, L, H, H), // ╇
        0x2548 => edge(L, H, H, H), // ╈
        0x2549 => edge(H, H, H, L), // ╉
        0x254A => edge(H, H, L, H), // ╊
        0x254B => edge(H, H, H, H), // ╋
        // Double lines, corners, tees, and crosses, including single/double mixes.
        0x2550 => edge(N, N, D, D), // ═
        0x2551 => edge(D, D, N, N), // ║
        0x2552 => edge(N, L, N, D), // ╒
        0x2553 => edge(N, D, N, L), // ╓
        0x2554 => edge(N, D, N, D), // ╔
        0x2555 => edge(N, L, D, N), // ╕
        0x2556 => edge(N, D, L, N), // ╖
        0x2557 => edge(N, D, D, N), // ╗
        0x2558 => edge(L, N, N, D), // ╘
        0x2559 => edge(D, N, N, L), // ╙
        0x255A => edge(D, N, N, D), // ╚
        0x255B => edge(L, N, D, N), // ╛
        0x255C => edge(D, N, L, N), // ╜
        0x255D => edge(D, N, D, N), // ╝
        0x255E => edge(L, L, N, D), // ╞
        0x255F => edge(D, D, N, L), // ╟
        0x2560 => edge(D, D, N, D), // ╠
        0x2561 => edge(L, L, D, N), // ╡
        0x2562 => edge(D, D, L, N), // ╢
        0x2563 => edge(D, D, D, N), // ╣
        0x2564 => edge(N, L, D, D), // ╤
        0x2565 => edge(N, D, L, L), // ╥
        0x2566 => edge(N, D, D, D), // ╦
        0x2567 => edge(L, N, D, D), // ╧
        0x2568 => edge(D, N, L, L), // ╨
        0x2569 => edge(D, N, D, D), // ╩
        0x256A => edge(L, L, D, D), // ╪
        0x256B => edge(D, D, L, L), // ╫
        0x256C => edge(D, D, D, D), // ╬
        // Stubs and light/heavy transitions.
        0x2574 => edge(N, N, L, N), // ╴
        0x2575 => edge(L, N, N, N), // ╵
        0x2576 => edge(N, N, N, L), // ╶
        0x2577 => edge(N, L, N, N), // ╷
        0x2578 => edge(N, N, H, N), // ╸
        0x2579 => edge(H, N, N, N), // ╹
        0x257A => edge(N, N, N, H), // ╺
        0x257B => edge(N, H, N, N), // ╻
        0x257C => edge(N, N, L, H), // ╼
        0x257D => edge(L, H, N, N), // ╽
        0x257E => edge(N, N, H, L), // ╾
        0x257F => edge(H, L, N, N), // ╿
        _ => None,
    }
}

/// Returns whether any rectangles overlap over a positive area.
fn rects_overlap(rects: &[RectF]) -> bool {
    for (index, a) in rects.iter().enumerate() {
        for b in &rects[index + 1..] {
            let a_origin = a.origin();
            let b_origin = b.origin();
            let overlaps_x = a_origin.x().max(b_origin.x())
                < (a_origin.x() + a.width()).min(b_origin.x() + b.width());
            let overlaps_y = a_origin.y().max(b_origin.y())
                < (a_origin.y() + a.height()).min(b_origin.y() + b.height());
            if overlaps_x && overlaps_y {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
#[path = "box_drawing_tests.rs"]
mod tests;
