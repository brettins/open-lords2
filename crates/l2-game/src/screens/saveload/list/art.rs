//! C410 `[D]`: the game has no bin and no crossed swords this small; these are ours.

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

fn stamp(canvas: &mut Canvas, rows: &[&str], x: i32, y: i32, ink: u8) {
    for (dy, line) in rows.iter().enumerate() {
        for (dx, _) in line.bytes().enumerate().filter(|(_, b)| *b == b'#') {
            canvas.fill_rect(x + dx as i32, y + dy as i32, 1, 1, ink);
        }
    }
}
