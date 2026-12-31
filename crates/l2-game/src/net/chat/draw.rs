//! The chat plate of `Chat_Frame` (`0x00420316`), and the rows the room's log shares with it.

use super::{Line, Talk};
use crate::shell::{font, Face, Pen};
use crate::text::FontMetrics;
use l2_view::Canvas;

/// `FUN_004B414A(0, 0x18, 0)` with `g_spriteWidth` 0x1E and `g_spriteHeight` 0x20: 480 by 32 of colour 0 at
/// (0, 24), the map's whole width; the two lines at y 0x19 and 0x29. [V]
pub const PLATE_Y: i32 = 0x18;
pub const ROW: i32 = 0x10;
/// `[D]` white and from the left; the original's are centred (`FUN_004025D7`) in `penHighlight`,
/// the realm's own colour.
const PLATE_INK: u8 = font::DISABLED;
const TEXT_DOWN: i32 = 1;
const SWATCH: i32 = 10;
const GAP: i32 = 5;
const MARGIN: i32 = 8;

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
        canvas.fill_rect(x, y + 2, SWATCH, SWATCH, shield);
        pen.outline(canvas, x, y + 2, SWATCH, SWATCH, ink);
    }
    pen.text_in(face, canvas, x + SWATCH + GAP, y, &row.text, ink);
}

/// At the map's left edge, `width` across: 480 in a 640 frame. Returns the row under it, 0 with none.
pub fn draw_plate(canvas: &mut Canvas, pen: &Pen, talk: &Talk, left: i32, width: i32) -> i32 {
    if !talk.is_up() {
        return 0;
    }
    // `Chat_Frame` sets `DAT_005AEA40`: no emboss, `g_fontBody`. [V]
    let pen = &pen.flat();
    let heard = talk.heard.as_ref().map_or_else(Vec::new, |l| rows(pen, Face::Body, l, width - 2 * MARGIN));
    // The original's second line is the typed one, and its place stays when nobody types. [V]
    let typed = PLATE_Y + ROW * heard.len().max(1) as i32;
    canvas.fill_rect(left, PLATE_Y, width, typed + ROW - PLATE_Y, 0);
    for (i, row) in heard.iter().enumerate() {
        draw_row(canvas, pen, Face::Body, row, (left + MARGIN, PLATE_Y + TEXT_DOWN + ROW * i as i32), PLATE_INK);
    }
    if let Some(field) = &talk.typing {
        // `[D]` a caret; `Chat_Frame` draws none, and an empty line would show as a bare plate.
        let (x, y) = (left + MARGIN, typed + TEXT_DOWN);
        pen.body(canvas, x, y, &field.text(), PLATE_INK);
        field.draw_caret(canvas, x, y - 2, PLATE_INK, &FontMetrics::of(pen.assets));
    }
    typed + ROW
}
