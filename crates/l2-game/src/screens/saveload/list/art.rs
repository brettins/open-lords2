//! C410 `[D]`: the game has no bin and no crossed swords this small; these are ours.

use l2_formats::pl8::DecodedFrame;
use l2_view::Canvas;

use super::layout::RIM;
use crate::shell::font;

const BIN: [&str; 13] = [
    "...#####...",
    "...#...#...",
    "###########",
    "...........",
    ".#########.",
    ".#.#.#.#.#.",
    ".#.#.#.#.#.",
    ".#.#.#.#.#.",
    ".#.#.#.#.#.",
    ".#.#.#.#.#.",
    ".#.#.#.#.#.",
    ".#.#.#.#.#.",
    ".#########.",
];

pub const BIN_W: i32 = 11;

const SWORDS: [&str; 13] = [
    "##.........##",
    "###.......###",
    ".###.....###.",
    "..###...###..",
    "...###.###...",
    "....#####....",
    ".....###.....",
    "#...#####...#",
    "##.###.###.##",
    ".####...####.",
    "..##.....##..",
    ".####...####.",
    "##..#...#..##",
];

pub const SWORDS_W: i32 = 13;

pub fn bin(canvas: &mut Canvas, x: i32, y: i32, ink: u8) {
    stamp(canvas, &BIN, x, y, ink);
}

pub fn swords(canvas: &mut Canvas, x: i32, y: i32, ink: u8) {
    stamp(canvas, &SWORDS, x, y, ink);
}

/// [D] C410: the box `plate` holds, in a black line [`RIM`] wide; index 0 is the pixel its frames leave out.
pub fn rimmed(canvas: &mut Canvas, plate: Canvas) {
    let (w, h) = (plate.width, plate.height);
    let opaque: Vec<bool> = plate.pixels.iter().map(|&p| p != 0).collect();
    for i in (0..w * h).filter(|&i| opaque[i]) {
        let (x, y) = (i % w, i / w);
        let inside = x > 0 && y > 0 && x + 1 < w && y + 1 < h;
        if !(inside && opaque[i - 1] && opaque[i + 1] && opaque[i - w] && opaque[i + w]) {
            canvas.fill_rect(x as i32 - RIM, y as i32 - RIM, 2 * RIM + 1, 2 * RIM + 1, font::TEXT);
        }
    }
    canvas.blit(&DecodedFrame { width: w as u16, height: h as u16, indices: plate.pixels, opaque }, 0, 0);
}

fn stamp(canvas: &mut Canvas, rows: &[&str], x: i32, y: i32, ink: u8) {
    for (dy, line) in rows.iter().enumerate() {
        for (dx, _) in line.bytes().enumerate().filter(|(_, b)| *b == b'#') {
            canvas.fill_rect(x + dx as i32, y + dy as i32, 1, 1, ink);
        }
    }
}
