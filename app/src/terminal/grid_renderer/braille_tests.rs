use super::*;

const CELL_SIZES: [(f32, f32); 4] = [(7., 15.), (9., 18.), (10., 20.), (18., 40.)];

fn dots(c: char, width: f32, height: f32) -> SmallVec<[RectF; 8]> {
    rects(c, width, height).expect("braille code point")
}

fn overlaps(a: &RectF, b: &RectF) -> bool {
    a.min_x() < b.max_x() && b.min_x() < a.max_x() && a.min_y() < b.max_y() && b.min_y() < a.max_y()
}

#[test]
fn non_braille_is_unsupported() {
    assert!(rects('a', 9., 18.).is_none());
    assert!(rects('\u{27FF}', 9., 18.).is_none());
    assert!(rects('\u{2900}', 9., 18.).is_none());
}

#[test]
fn blank_pattern_has_no_dots() {
    assert!(dots('\u{2800}', 9., 18.).is_empty());
}

#[test]
fn all_patterns_are_well_formed_at_every_cell_size() {
    for (w, h) in CELL_SIZES {
        for code in 0x2800u32..=0x28FF {
            let c = char::from_u32(code).unwrap();
            let rects = dots(c, w, h);
            let set_bits = (code & 0xFF).count_ones() as usize;
            assert_eq!(rects.len(), set_bits, "{c:?} at {w}x{h}");

            let first = rects.first().map(|r| r.size());
            for (i, r) in rects.iter().enumerate() {
                assert!(
                    r.min_x() >= 0. && r.min_y() >= 0. && r.max_x() <= w && r.max_y() <= h,
                    "{c:?} at {w}x{h}: {r:?} outside cell"
                );
                assert_eq!(Some(r.size()), first, "{c:?} at {w}x{h}: dot sizes differ");
                for other in &rects[i + 1..] {
                    assert!(!overlaps(r, other), "{c:?} at {w}x{h}: {r:?} overlaps {other:?}");
                }
            }
        }
    }
}

#[test]
fn bit_to_position_mapping() {
    for (w, h) in CELL_SIZES {
        let (cx, cy) = (w / 2., h / 2.);
        let center = |c: char| {
            let r = dots(c, w, h)[0];
            (r.center().x(), r.center().y())
        };
        let (x, y) = center('\u{2801}');
        assert!(x < cx && y < cy, "top-left at {w}x{h}");
        let (x, y) = center('\u{2808}');
        assert!(x > cx && y < cy, "top-right at {w}x{h}");
        let (x, y) = center('\u{2840}');
        assert!(x < cx && y > cy, "bottom-left at {w}x{h}");
        let (x, y) = center('\u{2880}');
        assert!(x > cx && y > cy, "bottom-right at {w}x{h}");
    }
}

/// Dot origins for U+28FF in a 9x18 cell, derived by hand from Ghostty's
/// layout: dot 2, column origins xm = 1 and xm + dot + xs = 6, row origins
/// ((2r + 1) * 18 - 4 * dot + 4) / 8 = 1, 6, 10, 15.
#[test]
fn full_pattern_9x18_exact_rects() {
    let expected = [
        (1., 1.),
        (1., 6.),
        (1., 10.),
        (6., 1.),
        (6., 6.),
        (6., 10.),
        (1., 15.),
        (6., 15.),
    ];
    let got = dots('\u{28FF}', 9., 18.);
    assert_eq!(got.len(), 8);
    let size = got[0].size();
    assert_eq!(size.x(), size.y());
    let mut got: Vec<(f32, f32)> = got.iter().map(|r| (r.min_x(), r.min_y())).collect();
    got.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut want = expected.to_vec();
    want.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(got, want);
}

#[test]
fn degenerate_cells_do_not_panic() {
    for (w, h) in [(0., 0.), (1., 1.), (0., 18.), (9., 0.), (-3., -3.), (2., 3.)] {
        for code in 0x2800u32..=0x28FF {
            let rects = dots(char::from_u32(code).unwrap(), w, h);
            for r in rects {
                assert!(r.max_x() <= w.max(0.) && r.max_y() <= h.max(0.));
            }
        }
    }
}
