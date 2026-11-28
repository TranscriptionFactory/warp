use super::super::box_drawing::rects;
use super::*;

/// Device-pixel cell sizes: 7x15, 9x18, and 10x20 at scale 1, and 18x40 at
/// scale 2.
const CELL_SIZES: [(f32, f32); 4] = [(7.0, 15.0), (9.0, 18.0), (10.0, 20.0), (36.0, 80.0)];

const ROUNDED_CORNERS: [char; 4] = ['╭', '╮', '╯', '╰'];

const STROKED: [char; 5] = ['╱', '╲', '╳', '\u{e0b1}', '\u{e0b3}'];

/// Returns the x range of a rect.
fn x_range(rect: RectF) -> (f32, f32) {
    (rect.origin().x(), rect.origin().x() + rect.width())
}

/// Returns the y range of a rect.
fn y_range(rect: RectF) -> (f32, f32) {
    (rect.origin().y(), rect.origin().y() + rect.height())
}

/// Returns the single rect of a straight light box-drawing line.
fn straight_line(c: char, width: f32, height: f32) -> RectF {
    let line = rects(c, width, height, StrokeMetrics::new(width, height));
    assert_eq!(line.len(), 1, "{c:?} at {width}x{height}");
    line[0]
}

/// Returns the coverage of the pixel at `column`, `row`, or 0 when uncovered.
fn coverage_at(runs: &[(RectF, u8)], column: f32, row: f32) -> u8 {
    runs.iter()
        .find(|(rect, _)| {
            let (x0, x1) = x_range(*rect);
            rect.origin().y() == row && column >= x0 && column < x1
        })
        .map_or(0, |&(_, coverage)| coverage)
}

/// Verifies that each arm of a rounded corner ends at its cell edge on exactly
/// the band of the adjacent '─' or '│'.
#[test]
fn rounded_corner_arms_meet_straight_lines() {
    for (width, height) in CELL_SIZES {
        let horizontal = y_range(straight_line('─', width, height));
        let vertical = x_range(straight_line('│', width, height));
        for c in ROUNDED_CORNERS {
            let corner = rounded_corner(c, width, height, StrokeMetrics::new(width, height))
                .unwrap_or_else(|| panic!("{c:?} at {width}x{height}"));
            let (x0, x1) = x_range(corner.bounds);
            let (y0, y1) = y_range(corner.bounds);
            let t = corner.thickness;
            assert_eq!(t, StrokeMetrics::new(width, height).light);

            let (horizontal_arm, reaches_side) = match corner.corner {
                Corner::TopLeft => ((y0, y0 + t), x1 == width),
                Corner::TopRight => ((y0, y0 + t), x0 == 0.0),
                Corner::BottomLeft => ((y1 - t, y1), x1 == width),
                Corner::BottomRight => ((y1 - t, y1), x0 == 0.0),
            };
            assert_eq!(horizontal_arm, horizontal, "{c:?} at {width}x{height}");
            assert!(reaches_side, "{c:?} at {width}x{height}");

            let (vertical_arm, reaches_end) = match corner.corner {
                Corner::TopLeft => ((x0, x0 + t), y1 == height),
                Corner::TopRight => ((x1 - t, x1), y1 == height),
                Corner::BottomLeft => ((x0, x0 + t), y0 == 0.0),
                Corner::BottomRight => ((x1 - t, x1), y0 == 0.0),
            };
            assert_eq!(vertical_arm, vertical, "{c:?} at {width}x{height}");
            assert!(reaches_end, "{c:?} at {width}x{height}");
        }
    }
}

/// Verifies that all geometry stays inside the cell, including for degenerate
/// and double-width cells, without panicking.
#[test]
fn geometry_stays_inside_cell() {
    let sizes = CELL_SIZES.into_iter().chain([
        (0.0, 0.0),
        (0.0, 10.0),
        (10.0, 0.0),
        (1.0, 1.0),
        (2.0, 3.0),
        (-4.0, 8.0),
        (18.0, 18.0),
        (72.0, 80.0),
    ]);
    for (width, height) in sizes {
        let metrics = StrokeMetrics::new(width, height);
        for c in ROUNDED_CORNERS {
            if let Some(corner) = rounded_corner(c, width, height, metrics) {
                let (x0, x1) = x_range(corner.bounds);
                let (y0, y1) = y_range(corner.bounds);
                assert!(x0 >= 0.0 && x1 <= width && x0 < x1, "{c:?} at {width}x{height}");
                assert!(y0 >= 0.0 && y1 <= height && y0 < y1, "{c:?} at {width}x{height}");
                assert!(corner.radius > 0.0);
                assert!(corner.radius <= (x1 - x0).min(y1 - y0) / 2.0);
                assert!(corner.thickness > 0.0);
            }
        }
        for c in STROKED {
            let runs = stroke_runs(c, width, height, metrics).expect("stroked glyph");
            for (rect, coverage) in &runs {
                let (x0, x1) = x_range(*rect);
                let (y0, y1) = y_range(*rect);
                assert!(x0 >= 0.0 && x1 <= width && x0 < x1, "{c:?} at {width}x{height}");
                assert!(y0 >= 0.0 && y1 <= height && y0 < y1, "{c:?} at {width}x{height}");
                assert!(*coverage > 0);
            }
        }
    }
}

/// Verifies that diagonals cover the corner pixels of the cell corners they
/// join, so diagonally adjacent cells form one line, and leave the other
/// corners empty.
#[test]
fn diagonals_run_corner_to_corner() {
    for (width, height) in CELL_SIZES {
        let metrics = StrokeMetrics::new(width, height);
        let (last_column, last_row) = (width - 1.0, height - 1.0);

        let rising = stroke_runs('╱', width, height, metrics).unwrap();
        assert!(coverage_at(&rising, 0.0, last_row) > 0);
        assert!(coverage_at(&rising, last_column, 0.0) > 0);
        assert_eq!(coverage_at(&rising, 0.0, 0.0), 0);
        assert_eq!(coverage_at(&rising, last_column, last_row), 0);

        let falling = stroke_runs('╲', width, height, metrics).unwrap();
        assert!(coverage_at(&falling, 0.0, 0.0) > 0);
        assert!(coverage_at(&falling, last_column, last_row) > 0);
        assert_eq!(coverage_at(&falling, 0.0, last_row), 0);
        assert_eq!(coverage_at(&falling, last_column, 0.0), 0);

        let cross = stroke_runs('╳', width, height, metrics).unwrap();
        for (column, row) in [
            (0.0, 0.0),
            (last_column, 0.0),
            (0.0, last_row),
            (last_column, last_row),
        ] {
            assert!(coverage_at(&cross, column, row) > 0);
        }
    }
}

/// Verifies that stroke runs never cover a pixel twice, so translucent colors
/// composite once where the strokes of '╳' cross.
#[test]
fn stroke_runs_are_disjoint() {
    for (width, height) in CELL_SIZES {
        for c in STROKED {
            let runs = stroke_runs(c, width, height, StrokeMetrics::new(width, height)).unwrap();
            for (index, (a, _)) in runs.iter().enumerate() {
                for (b, _) in &runs[index + 1..] {
                    let (ax0, ax1) = x_range(*a);
                    let (bx0, bx1) = x_range(*b);
                    let overlaps = a.origin().y() == b.origin().y() && ax0 < bx1 && bx0 < ax1;
                    assert!(!overlaps, "{c:?} at {width}x{height}");
                }
            }
        }
    }
}

/// Verifies that the thin powerline arrows point the right way: the tip column
/// is covered at mid-height and the opposite edge is covered at the top.
#[test]
fn thin_powerline_arrows_point_outward() {
    for (width, height) in CELL_SIZES {
        let metrics = StrokeMetrics::new(width, height);
        let (last_column, mid_row) = (width - 1.0, (height / 2.0).floor());

        let right = stroke_runs('\u{e0b1}', width, height, metrics).unwrap();
        assert!(coverage_at(&right, last_column, mid_row) > 0);
        assert!(coverage_at(&right, 0.0, 0.0) > 0);
        assert_eq!(coverage_at(&right, 0.0, mid_row), 0);

        let left = stroke_runs('\u{e0b3}', width, height, metrics).unwrap();
        assert!(coverage_at(&left, 0.0, mid_row) > 0);
        assert!(coverage_at(&left, last_column, 0.0) > 0);
        assert_eq!(coverage_at(&left, last_column, mid_row), 0);
    }
}

/// Verifies that unrelated characters produce no geometry.
#[test]
fn other_characters_are_unsupported() {
    let metrics = StrokeMetrics::new(9.0, 18.0);
    for c in ['─', '┌', 'a', '\u{e0b0}'] {
        assert!(rounded_corner(c, 9.0, 18.0, metrics).is_none());
        assert!(stroke_runs(c, 9.0, 18.0, metrics).is_none());
    }
}
