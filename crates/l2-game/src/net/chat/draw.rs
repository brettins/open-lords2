//! The chat lines of `Chat_Frame` (`0x00420316`), and the rows the room's log shares with them.

use super::{Line, Talk};
use crate::shell::{font, Face, Pen, ShellAssets};
use crate::text::FontMetrics;
use l2_view::Canvas;

/// `FUN_004B414A(0, 0x18, 0)` with `g_spriteWidth` 0x1E and `g_spriteHeight` 0x20: 480 by 32 of colour 0 at
/// (0, 24), the map's whole width; the two lines at y 0x19 and 0x29. [V] `[D]` ours keeps the place and draws
/// no plate: the text has a dark edge instead.
pub const TOP: i32 = 0x18;
pub const ROW: i32 = 0x10;
/// `[D]` white and from the left; the original's are centred (`FUN_004025D7`) in `penHighlight`,
/// the realm's own colour.
const INK: u8 = font::DISABLED;
/// Entry 0 is black under every palette (#218).
const EDGE: u8 = 0;
/// `[D]` one pixel all round, and a shadow one further down and right.
const EDGES: [(i32, i32); 11] =
    [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1), (2, 1), (1, 2), (2, 2)];
const TEXT_DOWN: i32 = 2;
/// `[D]` `Fntl2_9.pl8`; the original's is `g_fontBody`, whose black-letter capitals are hard to read over the map.
pub const FACE: Face = Face::Small;
const SWATCH: i32 = 10;
const GAP: i32 = 5;
const MARGIN: i32 = 8;
/// `[D]` up to [`FACE`]'s foot, and wide enough to see.
const CARET_UP: i32 = 6;
const CARET_W: i32 = 7;
/// `[D]` what a typed line may take in a 640 frame, in [`FACE`]: `Chat_Toggle`'s 0x1D6 leaves no room for the shield and the caret.
pub const TYPED_W: i32 = 480 - 3 * MARGIN - SWATCH - GAP - CARET_W;

pub fn metrics(assets: &ShellAssets) -> FontMetrics<'_> {
    FontMetrics(assets.small.as_ref())
}

/// One row of a line: the first carries the sender's colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub shield: Option<u8>,
    pub text: String,
}

/// `[D]` the sender's name before the line, as `Net_PostChat` (`0x004B79E3`)'s `"%s: %s"`: `Chat_Frame`
/// tells the players apart by the text's colour alone. Wrapped to `width`; a word too wide for a row is cut, and
/// a run of spaces becomes one, because `message::break_lines` stops wrapping at spaces and a word that
/// together fill a row.
pub fn rows(pen: &Pen, face: Face, line: &Line, width: i32) -> Vec<Row> {
    let width = width - SWATCH - GAP;
    let mut words: Vec<String> = Vec::new();
    for word in format!("{}: {}", line.name, line.text).split(' ').filter(|w| !w.is_empty()) {
        let mut piece = String::from(" ");
        for c in word.chars() {
            piece.push(c);
            if pen.width_in(face, &piece) >= width {
                piece.pop();
                words.push(std::mem::replace(&mut piece, format!(" {c}")));
            }
        }
        words.push(piece);
    }
    let text = words.concat();
    let text = text.trim_start();
    let first = |i| (i == 0).then_some(line.shield);
    pen.wrap_in(face, text, width).into_iter().enumerate().map(|(i, text)| Row { shield: first(i), text }).collect()
}

pub fn draw_row(canvas: &mut Canvas, pen: &Pen, face: Face, row: &Row, (x, y): (i32, i32), ink: u8) {
    if let Some(shield) = row.shield.and_then(l2_view::chrome::realm_pen) {
        canvas.fill_rect(x, y + 2, SWATCH, SWATCH, if ink == EDGE { EDGE } else { shield });
        pen.outline(canvas, x, y + 2, SWATCH, SWATCH, ink);
    }
    pen.text_in(face, canvas, x + SWATCH + GAP, y, &row.text, ink);
}

/// `draw` in black at each of [`EDGES`], then in [`INK`] on top.
fn edged(mut draw: impl FnMut((i32, i32), u8)) {
    EDGES.into_iter().for_each(|by| draw(by, EDGE));
    draw((0, 0), INK);
}

/// `own`: this seat's shield. At the map's left edge, `width` across: 480 in a 640 frame. Returns the row under it, 0 with none.
pub fn draw_lines(canvas: &mut Canvas, pen: &Pen, talk: &Talk, own: Option<u8>, (left, width): (i32, i32)) -> i32 {
    if !talk.is_up() {
        return 0;
    }
    // `Chat_Frame` sets `DAT_005AEA40`: no emboss. [V]
    let pen = &pen.flat();
    let heard = talk.heard.as_ref().map_or_else(Vec::new, |l| rows(pen, FACE, l, width - 2 * MARGIN));
    // The original's second line is the typed one, and its place stays when nobody types. [V]
    let typed = TOP + ROW * heard.len().max(1) as i32;
    let x = left + MARGIN;
    for (i, row) in heard.iter().enumerate() {
        let y = TOP + TEXT_DOWN + ROW * i as i32;
        edged(|(dx, dy), ink| draw_row(canvas, pen, FACE, row, (x + dx, y + dy), ink));
    }
    if let Some(field) = &talk.typing {
        // `[D]` the shield and a caret; `Chat_Frame` draws neither, and an empty line would show as nothing.
        let (row, m) = (Row { shield: own, text: field.text() }, metrics(pen.assets));
        edged(|(dx, dy), ink| {
            let (x, y) = (x + dx, typed + TEXT_DOWN + dy);
            draw_row(canvas, pen, FACE, &row, (x, y), ink);
            let x = x + SWATCH + GAP;
            field.draw_caret(canvas, x, y - CARET_UP, ink, &m);
            if field.caret_lit() {
                // `Edit_DrawCaret` (`0x0040ACCE`) is 2 wide past the last letter.
                canvas.fill_rect(x + field.caret_x(&m) - 1, y - CARET_UP + 0x10, CARET_W, 2, ink);
            }
        });
    }
    typed + ROW + TEXT_DOWN
}
