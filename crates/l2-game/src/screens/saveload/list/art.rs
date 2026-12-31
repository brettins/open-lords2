//! C410 `[D]`: the game has no bin; this one is ours.

use l2_view::Canvas;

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

pub fn bin(canvas: &mut Canvas, x: i32, y: i32, ink: u8) {
    for (dy, line) in BIN.iter().enumerate() {
        for (dx, _) in line.bytes().enumerate().filter(|(_, b)| *b == b'#') {
            canvas.fill_rect(x + dx as i32, y + dy as i32, 1, 1, ink);
        }
    }
}
