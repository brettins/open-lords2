//! C259: on a sharp canvas the body face's text is drawn a second time, in
//! `Fntl2_22.pl8` at [`SIZE`] hundredths on the 3x plane, spaced by ink. The 1x draw
//! still happens beneath, so layout, measures and draw audits are unchanged. Column i
//! covers [round(i*s), round((i+1)*s)); frame row r covers 36 + [round((r-18)*s),
//! round((r-17)*s)) from the line's top, so the face's baseline row 18 lands on body's
//! tripled baseline at any size. The owner's tuner draws by the same rule.

use super::*;
use l2_formats::DecodedFrame;
use l2_view::sharp::SCALE;
use l2_view::Canvas;

const S: i32 = SCALE as i32;
/// The owner's tuner values, 2026-10-14: size 1.85, gap 4 px (3 when 4 would outrun
/// the 1x run), word space 14 px.
pub const SIZE: i32 = 185;
pub const GAP: i32 = 4;
pub const GAP_TIGHT: i32 = 3;
pub const WORD: i32 = 14;
/// The baseline rows of `Fntl2_22` and `Fntl2_14`, and body's tripled baseline in plane pixels.
pub(crate) const BASE_ROW: i32 = 18;
pub(crate) const BODY_BASE_ROW: i32 = 12;
/// `Fntl2_9`'s, read off its `l`.
pub(crate) const SMALL_BASE_ROW: i32 = 11;
const BASE_PX: i32 = BODY_BASE_ROW * S;

/// `n / 100`, rounded half up, as the tuner's `Math.round`.
fn hundredths(n: i32) -> i32 {
    (n + 50).div_euclid(100)
}

#[derive(Clone, Copy)]
pub(super) enum Anchor {
    Left,
    Mid,
    Right,
}

#[derive(Clone, Copy)]
pub(super) enum Ink<'a> {
    Style(&'a Style),
    Dropped(u8),
}

/// C259's lifts in heading rows, as the owner set them on the tuner.
pub fn lift(c: char) -> i32 {
    match c {
        '.' => 3,
        '?' => 2,
        '!' | '\'' => 1,
        ':' => -1,
        '0'..='9' => 1,
        _ => 0,
    }
}

struct Placed {
    frame: std::sync::Arc<DecodedFrame>,
    from: i32,
    left: i32,
    dx: i32,
    c: char,
}

fn ink_cols(frame: &DecodedFrame, from: i32) -> Option<(i32, i32)> {
    let w = frame.width as i32;
    let cols = (0..w).filter(|&col| (from..frame.height as i32).any(|row| frame.opaque[(row * w + col) as usize]));
    let v: Vec<i32> = cols.collect();
    Some((*v.first()?, *v.last()?))
}

fn layout(face: &Font, s: &str, gap: i32) -> (Vec<Placed>, i32) {
    let (mut out, mut pen, mut end) = (Vec::new(), 0, 0);
    for c in s.chars() {
        let Some(frame) = face.glyph(c) else {
            pen += WORD;
            continue;
        };
        let from = face.overhang(c, &frame);
        let (left, right) = ink_cols(&frame, from).unwrap_or((0, frame.width as i32 - 1));
        out.push(Placed { frame, from, left, dx: pen, c });
        end = pen + hundredths((right - left + 1) * SIZE);
        pen = end + gap;
    }
    (out, end.max(pen - gap).max(0))
}

/// `y` is the line's top on the plane; `lift` in face rows.
fn blit_scaled(canvas: &mut Canvas, p: &Placed, x: i32, y: i32, lift: i32, colour: u8) {
    let w = p.frame.width as i32;
    let row_y = |r: i32| y + BASE_PX + hundredths((r - lift - BASE_ROW) * SIZE);
    for row in p.from..p.frame.height as i32 {
        let (y0, y1) = (row_y(row), row_y(row + 1));
        for col in 0..w {
            if !p.frame.opaque[(row * w + col) as usize] {
                continue;
            }
            let i = col - p.left;
            let (x0, x1) = (x + hundredths(i * SIZE), x + hundredths((i + 1) * SIZE));
            for py in y0..y1 {
                for px in x0..x1 {
                    canvas.sharp_set(px, py, colour);
                }
            }
        }
    }
}

pub(super) fn draw(body: &Font, face: &Font, canvas: &mut Canvas, x: i32, y: i32, s: &str, ink: Ink, anchor: Anchor) -> i32 {
    let adv1: i32 = s.chars().map(|c| body.glyph(c).map_or(SPACE_ADVANCE, |f| f.width as i32 + 1)).sum();
    let (mut placed, mut w3) = layout(face, s, GAP);
    if w3 > adv1 * S {
        (placed, w3) = layout(face, s, GAP_TIGHT);
    }
    let sx = x * S
        + match anchor {
            Anchor::Left => 0,
            Anchor::Mid => (adv1 * S - w3) / 2,
            Anchor::Right => adv1 * S - w3,
        };
    let (x0, x1) = (x.min(sx / S) - 2, (x + adv1).max((sx + w3) / S + 1) + 2);
    let (y0, y1) = (y - 4, y + body.line.max(16) + 8);
    canvas.sharp_seed(x0, y0, x1, y1);
    let advance = match ink {
        Ink::Style(style) => body.draw_plain(canvas, x, y, s, style),
        Ink::Dropped(colour) => body.dropped_plain(canvas, x, y, s, colour),
    };
    canvas.sharp_claim(x0, y0, x1, y1);
    for p in &placed {
        let (gx, gy, up) = (sx + p.dx, y * S, lift(p.c));
        match ink {
            Ink::Style(style) => {
                if let Some((hi, lo)) = style.shadow {
                    blit_scaled(canvas, p, gx, gy - 2, up, hi);
                    blit_scaled(canvas, p, gx, gy + 2, up, lo);
                }
                blit_scaled(canvas, p, gx, gy, up, style.colour_of(p.c));
            }
            Ink::Dropped(colour) => {
                blit_scaled(canvas, p, gx + 2, gy + 2, up, DROP_SHADOW_COLOUR);
                blit_scaled(canvas, p, gx, gy, up, colour);
            }
        }
    }
    advance
}
