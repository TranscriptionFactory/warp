use super::*;

const CELL_WIDTH: f32 = 8.0;
const CELL_HEIGHT: f32 = 18.0;

/// Returns procedural rectangles for the standard test cell size.
fn standard_rects(c: char) -> SmallVec<[RectF; 8]> {
    cell_rects(c, CELL_WIDTH, CELL_HEIGHT)
}

/// Returns procedural rectangles using metrics derived from the given cell size.
fn cell_rects(c: char, width: f32, height: f32) -> SmallVec<[RectF; 8]> {
    rects(c, width, height, StrokeMetrics::new(width, height))
}

/// Returns whether the rectangles cover the given point.
fn covers_point(rects: &[RectF], x: f32, y: f32) -> bool {
    rects.iter().any(|rect| {
        let origin = rect.origin();
        x >= origin.x()
            && x < origin.x() + rect.width()
            && y >= origin.y()
            && y < origin.y() + rect.height()
    })
}

/// Returns the covered height at a horizontal position.
fn covered_height_at_x(rects: &[RectF], x: f32) -> f32 {
    rects
        .iter()
        .filter(|rect| {
            let origin = rect.origin();
            x >= origin.x() && x < origin.x() + rect.width()
        })
        .map(|rect| rect.height())
        .sum()
}

/// Returns the covered width at a vertical position.
fn covered_width_at_y(rects: &[RectF], y: f32) -> f32 {
    rects
        .iter()
        .filter(|rect| {
            let origin = rect.origin();
            y >= origin.y() && y < origin.y() + rect.height()
        })
        .map(|rect| rect.width())
        .sum()
}

/// Verifies that vertical lines reach both cell edges.
#[test]
fn vertical_line_fills_cell_height() {
    for (width, height) in [(8.0, 18.0), (10.0, 22.0), (13.0, 30.0), (7.0, 15.0)] {
        let rects = cell_rects('│', width, height);
        let top = rects
            .iter()
            .map(|rect| rect.origin().y())
            .fold(f32::INFINITY, f32::min);
        let bottom = rects
            .iter()
            .map(|rect| rect.origin().y() + rect.height())
            .fold(f32::NEG_INFINITY, f32::max);
        assert_eq!(top, 0.0);
        assert_eq!(bottom, height);
    }
}

/// Verifies that stacked vertical lines leave no uncovered seam.
#[test]
fn vertical_line_has_no_stacked_seam() {
    for (width, height) in [(8.0, 18.0), (10.0, 22.0), (7.0, 15.0)] {
        let rects = cell_rects('│', width, height);
        let stroke_x = width / 2.0;
        assert!(covers_point(&rects, stroke_x, height - 0.01));
        assert!(covers_point(&rects, stroke_x, 0.0));
    }
}

/// Verifies that horizontal lines reach both cell edges.
#[test]
fn horizontal_line_fills_cell_width() {
    let rects = standard_rects('─');
    let left = rects
        .iter()
        .map(|rect| rect.origin().x())
        .fold(f32::INFINITY, f32::min);
    let right = rects
        .iter()
        .map(|rect| rect.origin().x() + rect.width())
        .fold(f32::NEG_INFINITY, f32::max);
    assert_eq!(left, 0.0);
    assert_eq!(right, CELL_WIDTH);
}

/// Verifies that a cross reaches every cell edge.
#[test]
fn cross_covers_all_edges() {
    let rects = standard_rects('┼');
    let center_x = CELL_WIDTH / 2.0;
    let center_y = CELL_HEIGHT / 2.0;
    assert!(covers_point(&rects, center_x, 0.0));
    assert!(covers_point(&rects, center_x, CELL_HEIGHT - 0.01));
    assert!(covers_point(&rects, 0.0, center_y));
    assert!(covers_point(&rects, CELL_WIDTH - 0.01, center_y));
}

/// Verifies that junction rectangles remain disjoint.
#[test]
fn junction_rects_do_not_overlap() {
    for c in ['┼', '╋', '├', '┤', '┬', '┴', '┌', '┐', '└', '┘'] {
        for (width, height) in [(8.0, 18.0), (11.0, 24.0), (7.0, 15.0)] {
            let rects = cell_rects(c, width, height);
            assert!(
                !rects_overlap(&rects),
                "{c:?} produced overlapping rects for cell {width}x{height}"
            );
        }
    }
}

/// Verifies snapped cell widths do not change a grid's stroke thickness.
#[test]
fn stroke_thickness_is_stable_across_snapped_cell_widths() {
    let metrics = StrokeMetrics::new(9.0 * 1.25, 18.0 * 1.25);
    let narrow = rects('─', 11.0, 23.0, metrics);
    let wide = rects('─', 12.0, 23.0, metrics);

    assert_eq!(narrow[0].height(), 1.0);
    assert_eq!(wide[0].height(), narrow[0].height());
}

/// Verifies that straight transition glyphs retain each arm's weight.
#[test]
fn mixed_weight_transitions_preserve_each_arm_weight() {
    for (c, left, right) in [('╼', 1.0, 2.0), ('╾', 2.0, 1.0)] {
        let rects = standard_rects(c);
        assert_eq!(covered_height_at_x(&rects, CELL_WIDTH * 0.25), left);
        assert_eq!(covered_height_at_x(&rects, CELL_WIDTH * 0.75), right);
    }

    for (c, up, down) in [('╽', 1.0, 2.0), ('╿', 2.0, 1.0)] {
        let rects = standard_rects(c);
        assert_eq!(covered_width_at_y(&rects, CELL_HEIGHT * 0.25), up);
        assert_eq!(covered_width_at_y(&rects, CELL_HEIGHT * 0.75), down);
    }
}

/// Verifies that heavy strokes are visibly thicker.
#[test]
fn heavy_line_is_thicker_than_light() {
    let light_width: f32 = standard_rects('│').iter().map(|rect| rect.width()).sum();
    let heavy_width: f32 = standard_rects('┃').iter().map(|rect| rect.width()).sum();
    assert!(heavy_width > light_width);
}

/// Verifies that unsupported glyphs return no procedural geometry.
#[test]
fn unsupported_glyphs_return_no_rects() {
    for c in ['╭', '╱', 'a', ' '] {
        assert!(!is_supported(c));
        assert!(standard_rects(c).is_empty());
    }
}

/// Verifies that support detection matches generated geometry.
#[test]
fn supported_glyphs_have_rects() {
    for codepoint in 0x2500u32..=0x257F {
        let c = char::from_u32(codepoint).unwrap();
        assert_eq!(
            is_supported(c),
            !standard_rects(c).is_empty(),
            "mismatch for U+{codepoint:04X} {c:?}"
        );
    }
}

/// Cell sizes covering odd dimensions, a small cell, and a 2x-scale cell.
const CELL_SIZES: [(f32, f32); 6] = [
    (8.0, 18.0),
    (7.0, 15.0),
    (9.0, 19.0),
    (11.0, 24.0),
    (13.0, 31.0),
    (18.0, 40.0),
];

/// A cell edge that box-drawing arms can reach.
#[derive(Debug, Clone, Copy)]
enum Side {
    Up,
    Down,
    Left,
    Right,
}

/// Returns the sorted bands along `side` covered by rects touching that cell edge.
fn edge_bands(rects: &[RectF], side: Side, width: f32, height: f32) -> Vec<(f32, f32)> {
    let mut bands: Vec<(f32, f32)> = rects
        .iter()
        .filter(|rect| match side {
            Side::Up => rect.origin().y() == 0.0,
            Side::Down => rect.origin().y() + rect.height() == height,
            Side::Left => rect.origin().x() == 0.0,
            Side::Right => rect.origin().x() + rect.width() == width,
        })
        .map(|rect| match side {
            Side::Up | Side::Down => (rect.origin().x(), rect.origin().x() + rect.width()),
            Side::Left | Side::Right => (rect.origin().y(), rect.origin().y() + rect.height()),
        })
        .collect();
    bands.sort_by(|a, b| a.0.total_cmp(&b.0));
    bands
}

/// Returns the straight glyph whose arms define the reference bands for an
/// arm of `weight` on `side`.
fn reference_glyph(side: Side, weight: Weight) -> char {
    match (side, weight) {
        (Side::Up | Side::Down, Weight::Light) => '│',
        (Side::Up | Side::Down, Weight::Heavy) => '┃',
        (Side::Up | Side::Down, Weight::Double) => '║',
        (Side::Left | Side::Right, Weight::Light) => '─',
        (Side::Left | Side::Right, Weight::Heavy) => '━',
        (Side::Left | Side::Right, Weight::Double) => '═',
    }
}

/// Verifies every code point through U+256C yields disjoint, in-bounds rects.
#[test]
fn box_drawing_through_double_cross_yields_disjoint_in_bounds_rects() {
    for codepoint in 0x2500u32..=0x256C {
        let c = char::from_u32(codepoint).unwrap();
        assert!(is_supported(c), "U+{codepoint:04X} {c:?} is unsupported");
        for (width, height) in CELL_SIZES {
            let rects = cell_rects(c, width, height);
            assert!(!rects.is_empty(), "{c:?} has no rects at {width}x{height}");
            assert!(
                !rects_overlap(&rects),
                "{c:?} produced overlapping rects at {width}x{height}"
            );
            for rect in &rects {
                let origin = rect.origin();
                assert!(
                    origin.x() >= 0.0
                        && origin.y() >= 0.0
                        && origin.x() + rect.width() <= width
                        && origin.y() + rect.height() <= height,
                    "{c:?} produced out-of-bounds rect {rect:?} at {width}x{height}"
                );
            }
        }
    }
}

/// Verifies each arm reaches its cell edge with the same bands as the straight
/// glyph of its weight, and no rect reaches an edge without an arm.
#[test]
fn arms_meet_cell_edges_aligned_with_straight_glyphs() {
    for codepoint in 0x2500u32..=0x257F {
        let c = char::from_u32(codepoint).unwrap();
        let Some(arms) = edges(c) else {
            continue;
        };
        for (width, height) in CELL_SIZES {
            let rects = cell_rects(c, width, height);
            for (side, arm) in [
                (Side::Up, arms.up),
                (Side::Down, arms.down),
                (Side::Left, arms.left),
                (Side::Right, arms.right),
            ] {
                let bands = edge_bands(&rects, side, width, height);
                let expected = match arm {
                    Some(weight) => {
                        let reference = cell_rects(reference_glyph(side, weight), width, height);
                        edge_bands(&reference, side, width, height)
                    }
                    None => Vec::new(),
                };
                assert_eq!(
                    bands, expected,
                    "{c:?} {side:?} arm misaligned at {width}x{height}"
                );
            }
        }
    }
}

/// Verifies a double line has two strokes separated by a gap.
#[test]
fn double_lines_have_two_separated_strokes() {
    for (width, height) in CELL_SIZES {
        for (c, side) in [('═', Side::Left), ('║', Side::Up)] {
            let bands = edge_bands(&cell_rects(c, width, height), side, width, height);
            assert_eq!(bands.len(), 2, "{c:?} at {width}x{height}");
            assert!(
                bands[0].1 < bands[1].0,
                "{c:?} strokes touch at {width}x{height}"
            );
        }
    }
}

/// Verifies the inner corner of a double junction stays open.
#[test]
fn double_cross_leaves_center_open() {
    for (width, height) in CELL_SIZES {
        let rects = cell_rects('╬', width, height);
        assert_eq!(rects.len(), 8);
        assert!(!covers_point(
            &rects,
            (width / 2.0).floor(),
            (height / 2.0).floor()
        ));
    }
}

/// Verifies dashed glyphs draw the expected number of evenly spaced dashes
/// that, with their gaps, span the cell.
#[test]
fn dashes_are_even_and_span_the_cell() {
    for (c, count, horizontal, reference) in [
        ('┄', 3, true, '─'),
        ('┅', 3, true, '━'),
        ('┆', 3, false, '│'),
        ('┇', 3, false, '┃'),
        ('┈', 4, true, '─'),
        ('┉', 4, true, '━'),
        ('┊', 4, false, '│'),
        ('┋', 4, false, '┃'),
        ('╌', 2, true, '─'),
        ('╍', 2, true, '━'),
        ('╎', 2, false, '│'),
        ('╏', 2, false, '┃'),
    ] {
        for (width, height) in CELL_SIZES {
            let length = if horizontal { width } else { height };
            if length < 2.0 * count as f32 {
                continue;
            }
            let rects = cell_rects(c, width, height);
            assert_eq!(rects.len(), count, "{c:?} dash count at {width}x{height}");

            let side = if horizontal { Side::Left } else { Side::Up };
            let reference_rects = cell_rects(reference, width, height);
            let stroke = edge_bands(&reference_rects, side, width, height);
            let mut segments: Vec<(f32, f32)> = rects
                .iter()
                .map(|rect| {
                    let origin = rect.origin();
                    let x_span = (origin.x(), origin.x() + rect.width());
                    let y_span = (origin.y(), origin.y() + rect.height());
                    let (across, along) = if horizontal {
                        (y_span, x_span)
                    } else {
                        (x_span, y_span)
                    };
                    assert_eq!(
                        vec![across],
                        stroke,
                        "{c:?} stroke band at {width}x{height}"
                    );
                    along
                })
                .collect();
            segments.sort_by(|a, b| a.0.total_cmp(&b.0));

            let mut gaps: Vec<f32> = segments
                .windows(2)
                .map(|pair| pair[1].0 - pair[0].1)
                .collect();
            gaps.push(segments[0].0 + length - segments[count - 1].1);
            let dashes: f32 = segments.iter().map(|(start, end)| end - start).sum();
            assert_eq!(dashes + gaps.iter().sum::<f32>(), length);

            let min_gap = gaps.iter().copied().fold(f32::INFINITY, f32::min);
            let max_gap = gaps.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            assert!(min_gap >= 1.0, "{c:?} dashes touch at {width}x{height}");
            assert!(
                max_gap - min_gap <= 1.0,
                "{c:?} uneven gaps {gaps:?} at {width}x{height}"
            );
        }
    }
}
