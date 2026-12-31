//! C410 `[D]`: the game has no bin and no digit that fits a county of the small map; these are ours.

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

/// 1 to 5, three pixels by five.
const DIGITS: [[u8; 5]; 5] = [
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b110, 0b001, 0b010, 0b100, 0b111],
    [0b110, 0b001, 0b010, 0b001, 0b110],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b110, 0b001, 0b110],
];

/// `n` centred on (x, y), `ink` on a plate one pixel wider all round.
pub fn digit(canvas: &mut Canvas, x: i32, y: i32, n: usize, ink: u8, plate: u8) {
    let Some(rows) = n.checked_sub(1).and_then(|n| DIGITS.get(n)) else { return };
    canvas.fill_rect(x - 2, y - 3, 5, 7, plate);
    for (dy, bits) in rows.iter().enumerate() {
        for dx in (0..3).filter(|dx| bits & (0b100 >> dx) != 0) {
            canvas.fill_rect(x - 1 + dx, y - 2 + dy as i32, 1, 1, ink);
        }
    }
}
