//! The chat lines of `Chat_Frame` (`0x00420316`), and the rows the room's log shares with them.

use super::{Line, Talk};
use crate::shell::{Face, Pen, ShellAssets};
use crate::text::{Metrics, TextField};
use l2_view::campaign::NEAR;
use l2_view::Canvas;

/// `[D]` the original's two lines are on a black plate, 480 by 32, at (0, 24): `FUN_004B414A(0, 0x18, 0)`. [V]
/// Ours stand at the foot of the map with no plate, in a cream the palette has close to: the original's are in
/// `penHighlight`, the realm's own colour.
pub const CREAM: [u8; 3] = [228, 214, 180];
/// `Palette_ToFullScreenEntries` (`0x0042F306`): entry 0 is black under every palette (#218).
const EDGE: u8 = 0;
/// `[D]` one pixel all round, and a shadow one further down and right.
const EDGES: [(i32, i32); 11] =
    [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1), (2, 1), (1, 2), (2, 2)];
/// `[D]` clear of the heartbeat, `status::HEART_RIM`.
pub const FOOT: i32 = NEAR.bottom() - 7;
/// `[D]` clear of "Battle Paused", `FUN_00423B4F`'s heading at y 0x1AE.
pub const PAUSED_FOOT: i32 = 0x1AE - 4;
const LEFT: i32 = 8;
/// `[D]` narrower than a 640 frame's map, 480, so End turn's hint has room.
pub const WIDTH: i32 = 400;
pub const ROW: i32 = 12;
/// `[D]` rows of messages, the newest lowest.
pub const ROWS: usize = 8;
const SWATCH: i32 = 7;
const GAP: i32 = 4;
/// `[D]` ours, no `L2.eng` group has it.
const SAY: &str = "Say:";
const SAY_W: i32 = 26;
/// `[D]` the line typed stands on a rule, this far under its top and the messages this far over it.
const RULE: i32 = 11;
const APART: i32 = 7;
const CARET_H: i32 = 11;
/// `[D]` what a typed line may take; `Chat_Toggle` (`0x0043600C`)'s 0x1D6 is of `g_fontBody`. The last letter may pass it.
pub const TYPED_W: i32 = WIDTH - SAY_W - 12;

/// `[D]` `Fnt_8.pl8`, or `Fntl2_9.pl8` for a character only that shows; the original's is `g_fontBody`.
pub struct Plain<'a>(pub &'a ShellAssets);

impl Plain<'_> {
    fn face(&self, c: char) -> Face {
        let shows = |face| self.0.face(face).is_none_or(|f| f.shows(c));
        if shows(Face::Eight) || !shows(Face::Small) { Face::Eight } else { Face::Small }
    }

    fn draw(&self, canvas: &mut Canvas, pen: &Pen, (x, y): (i32, i32), s: &str, ink: u8) {
        let mut x = x;
        for c in s.chars() {
            let face = self.face(c);
            // Their letters' feet are 5 rows apart.
            let y = if face == Face::Small { y - 5 } else { y };
            pen.text_in(face, canvas, x, y, c.encode_utf8(&mut [0; 4]), ink);
            x += self.advance(c);
        }
    }
}

impl Metrics for Plain<'_> {
    fn advance(&self, c: char) -> i32 {
        let s = c.to_string();
        self.0.face(self.face(c)).map_or_else(|| l2_view::text::width(&s), |f| f.width(&s))
    }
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
pub fn rows(m: &dyn Metrics, line: &Line, width: i32) -> Vec<Row> {
    let mut words: Vec<String> = Vec::new();
    for word in format!("{}: {}", line.name, line.text).split(' ').filter(|w| !w.is_empty()) {
        let mut piece = String::from(" ");
        for c in word.chars() {
            piece.push(c);
            if m.width(&piece.chars().collect::<Vec<_>>()) >= width {
                piece.pop();
                words.push(std::mem::replace(&mut piece, format!(" {c}")));
            }
        }
        words.push(piece);
    }
    let text = words.concat();
    let first = |i| (i == 0).then_some(line.shield);
    let lines = crate::message::break_lines(text.trim_start(), width, |c| m.advance(c));
    lines.into_iter().enumerate().map(|(i, text)| Row { shield: first(i), text }).collect()
}

/// The last `most`. The end of a line whose start is not among them is left out, unless it is all there is.
pub fn last(rows: &[Row], most: usize) -> &[Row] {
    let last = &rows[rows.len().saturating_sub(most)..];
    &last[last.iter().position(|r| r.shield.is_some()).unwrap_or(0)..]
}

pub fn swatch(canvas: &mut Canvas, pen: &Pen, shield: Option<u8>, (x, y, side): (i32, i32, i32), ink: u8) {
    if let Some(shield) = shield.and_then(l2_view::chrome::realm_pen) {
        canvas.fill_rect(x, y, side, side, if ink == EDGE { EDGE } else { shield });
        pen.outline(canvas, x, y, side, side, ink);
    }
}

fn edged(ink: u8, mut draw: impl FnMut((i32, i32), u8)) {
    EDGES.into_iter().for_each(|by| draw(by, EDGE));
    draw((0, 0), ink);
}

/// From `left`, the map's left edge, up from `foot`. The typed line's place stays when nobody types, as the
/// original's second line does [V].
pub fn draw_lines(canvas: &mut Canvas, pen: &Pen, talk: &Talk, ink: u8, (left, foot): (i32, i32)) {
    // `Chat_Frame` sets `DAT_005AEA40`: no emboss. [V]
    let (pen, plain, x) = (&pen.flat(), Plain(pen.assets), left + LEFT);
    let typed = foot - RULE - 3;
    let said: Vec<Row> = talk.heard.iter().flat_map(|h| rows(&plain, &h.line, WIDTH - SWATCH - GAP)).collect();
    let shown = last(&said, ROWS);
    let top = typed - APART - ROW * shown.len() as i32;
    for (i, row) in shown.iter().enumerate() {
        let y = top + ROW * i as i32;
        edged(ink, |(dx, dy), ink| {
            swatch(canvas, pen, row.shield, (x + dx, y + dy, SWATCH), ink);
            plain.draw(canvas, pen, (x + dx + SWATCH + GAP, y + dy), &row.text, ink);
        });
    }
    if let Some(field) = &talk.typing {
        edged(ink, |(dx, dy), ink| draw_typed(canvas, pen, &plain, field, (x + dx, typed + dy), ink));
    }
}

/// `[D]` `Chat_Frame` draws the text alone. The bar is 2 wide in overwrite, `Edit_Begin`'s default, and 1 in
/// insert; it does not blink, so an empty line always shows it.
fn draw_typed(canvas: &mut Canvas, pen: &Pen, plain: &Plain, field: &TextField, (x, y): (i32, i32), ink: u8) {
    plain.draw(canvas, pen, (x, y), SAY, ink);
    canvas.fill_rect(x, y + RULE, WIDTH, 1, ink);
    let x = x + SAY_W;
    plain.draw(canvas, pen, (x, y), &field.text(), ink);
    canvas.fill_rect(x + field.caret_x(plain), y - 2, 2 - field.inserting() as i32, CARET_H, ink);
}
