mod labels;
mod layout;

use super::*;
use l2_game::shell::font;
use l2_view::Canvas;

/// `font::DROP_SHADOW_COLOUR`, so ablating the constant cannot move the probe.
fn is_dropped(canvas: &Canvas, f: &font::Font, s: &str, at: (i32, i32)) -> bool {
    const SHADOW: u8 = 0x3F;
    let (w, h) = (f.width(s).max(1), f.height(s).max(1));
    let mut probe = Canvas::new(w as usize + 1, h as usize + 1);
    f.draw(&mut probe, 0, 0, s, &font::Style { colour: 1, shadow: None, caps: None });
    let ink = |x: i32, y: i32| {
        x < probe.width as i32 && y < probe.height as i32 && probe.at(x as usize, y as usize) == 1
    };
    let mut checked = 0;
    for y in 0..h {
        for x in 0..w {
            if ink(x, y) && !ink(x + 1, y + 1) {
                checked += 1;
                if canvas.at((at.0 + x + 1) as usize, (at.1 + y + 1) as usize) != SHADOW {
                    return false;
                }
            }
        }
    }
    checked > 0
}

fn ink_in(canvas: &Canvas, x: i32, y: i32, w: i32, h: i32, colour: u8) -> usize {
    (y..y + h)
        .flat_map(|py| (x..x + w).map(move |px| (px, py)))
        .filter(|&(px, py)| canvas.at(px as usize, py as usize) == colour)
        .count()
}

