// Dot layout adapted from Herdr (Apache-2.0), src/sprites.rs, which follows Ghostty.

use smallvec::SmallVec;
use warpui::geometry::rect::RectF;
use warpui::geometry::vector::vec2f;

/// Returns the cell-local device-pixel dot rectangles for a braille pattern
/// (U+2800..=U+28FF) in a cell of `width` x `height` device pixels, or `None`
/// for any other character. Dot sizing follows Ghostty, with vertical spacing
/// even across adjacent cells. Bit order is dots 1,2,3,7 down the left column
/// and 4,5,6,8 down the right column.
pub(super) fn rects(c: char, width: f32, height: f32) -> Option<SmallVec<[RectF; 8]>> {
    if !('\u{2800}'..='\u{28FF}').contains(&c) {
        return None;
    }
    let width = width.max(0.).round() as i32;
    let height = height.max(0.).round() as i32;

    let mut dot = (width / 4).min(height / 8);
    let (mut xs, ys) = (width / 4, height / 8);
    let (mut xm, ym) = (xs / 2, ys / 2);
    let mut xr = width - 2 * xm - xs - 2 * dot;
    let mut yr = height - 2 * ym - 3 * ys - 4 * dot;
    if xr >= 2 && yr >= 4 && dot == 0 {
        dot += 1;
        xr -= 2;
        yr -= 4;
    }
    if xr >= 2 && xm == 0 {
        xm = 1;
        xr -= 2;
    }
    if yr >= 2 && ym == 0 {
        yr -= 2;
    }
    if xr >= 1 {
        xs += 1;
        xr -= 1;
    }
    if yr >= 3 {
        yr -= 3;
    }
    if xr >= 2 {
        xm += 1;
        xr -= 2;
    }
    if yr >= 2 {
        yr -= 2;
    }
    if xr >= 2 && yr >= 4 {
        dot += 1;
    }

    let mut rects = SmallVec::new();
    if dot <= 0 {
        return Some(rects);
    }
    const DOTS: [(u32, i32, i32); 8] = [
        (0, 0, 0),
        (1, 0, 1),
        (2, 0, 2),
        (3, 1, 0),
        (4, 1, 1),
        (5, 1, 2),
        (6, 0, 3),
        (7, 1, 3),
    ];
    for (bit, col, row) in DOTS {
        if (c as u32) & (1 << bit) != 0 {
            let x = xm + col * (dot + xs);
            let y = ((2 * row + 1) * height - 4 * dot + 4) / 8;
            rects.push(RectF::new(
                vec2f(x as f32, y as f32),
                vec2f(dot as f32, dot as f32),
            ));
        }
    }
    Some(rects)
}

#[cfg(test)]
#[path = "braille_tests.rs"]
mod tests;
