//! The chat lines of `Chat_Frame` (`0x00420316`), and the rows the room's log shares with them.

use super::{typed_rows, Line, Talk, Typed};
use crate::input::Rect;
use crate::shell::{Face, Pen, ShellAssets};
use crate::text::Metrics;
use l2_view::campaign::NEAR;
use l2_view::Canvas;

/// `[D]` the original's two lines are on a black plate, 480 by 32, at (0, 24): `FUN_004B414A(0, 0x18, 0)`. [V]
/// Ours stand at the foot of the map with no plate, in a cream; the original's are in `penHighlight`, the realm's own colour.
pub const CREAM: [u8; 3] = [244, 232, 206];
/// `[D]` the entry [`CREAM`] is put in while the lines are up (`Machine::shown_palette`): `Base01.256` and `T32_bat1.256` have
/// nothing between (223, 207, 182) and white but greys and a pink. Of the install's `.pl8` files only `title`, `stnfield`,
/// `stnfiel2` and `sprite2b` have a pixel of 0xFE. [V]
pub const INK: u8 = 0xFE;
/// `Palette_ToFullScreenEntries` (`0x0042F306`): entry 0 is black under every palette (#218).
const EDGE: u8 = 0;
/// `[D]` one pixel all round, and a shadow one further down and right.
const EDGES: [(i32, i32); 11] =
    [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1), (2, 1), (1, 2), (2, 2)];
/// `[D]` clear of the heartbeat, `status::HEART_RIM`.
pub const FOOT: i32 = NEAR.bottom() - MARGIN;
/// `[D]` from the map's foot, and from the menu bar.
pub(super) const MARGIN: i32 = 7;
/// `[D]` clear of "Battle Paused".
pub const PAUSED_FOOT: i32 = crate::screens::battlefield::PAUSED_Y - 4;
pub(super) const LEFT: i32 = 4;
/// `[D]` clear of the turn timer, `turn_clock::FRAME_X`, the edge and shadow included.
pub const WIDTH: i32 = crate::turn_clock::FRAME_X - LEFT - 2;
pub const ROW: i32 = 12;
/// `[D]` rows of messages, the newest lowest.
pub const ROWS: usize = 8;
/// `[D]` C472: while this seat types.
pub const OPEN_ROWS: usize = 12;
pub(super) const SWATCH: i32 = 7;
pub(super) const GAP: i32 = 4;
/// `[D]` ours, no `L2.eng` group has it.
const SAY: &str = "Say:";
const SAY_W: i32 = 26;
/// `[D]` the line typed stands on a rule, this far under its top and the messages this far over it.
const RULE: i32 = 11;
const APART: i32 = 7;
const CARET_H: i32 = 11;
/// `[D]` a typed row; `Chat_Toggle` (`0x0043600C`)'s 0x1D6 is of `g_fontBody`.
pub const TYPED_W: i32 = WIDTH - SAY_W - 12;

/// `[D]` `Fnt_8.pl8`, or `Fntl2_9.pl8` for a character only it can draw; the original's is `g_fontBody`.
pub struct Plain<'a>(pub &'a ShellAssets);

impl Plain<'_> {
    fn face(&self, c: char) -> Face {
        if self.0.eight_shows(c) { Face::Eight } else { Face::Small }
    }

    pub(super) fn draw(&self, canvas: &mut Canvas, pen: &Pen, (x, y): (i32, i32), s: &str, ink: u8) {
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

pub fn edged(ink: u8, mut draw: impl FnMut((i32, i32), u8)) {
    EDGES.into_iter().for_each(|by| draw(by, EDGE));
    draw((0, 0), ink);
}

/// Where the lines stand.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    /// The map's left edge.
    pub left: i32,
    pub foot: i32,
}

struct Laid {
    said: Vec<Row>,
    top: i32,
    typed: Option<(bool, Typed)>,
    typed_y: i32,
}

/// Up from `foot`. The typed line's place stays when nobody types, as the original's second line does [V].
fn lay(plain: &Plain, talk: &Talk, place: Place) -> Laid {
    let typed = talk.typing.as_ref().map(|f| (f.inserting(), typed_rows(plain, &f.text(), f.caret(), TYPED_W)));
    let more = typed.as_ref().map_or(0, |t| t.1.rows.len() as i32 - 1);
    let typed_y = place.foot - RULE - 3 - ROW * more;
    let said: Vec<Row> = talk.shown().flat_map(|l| rows(plain, l, WIDTH - SWATCH - GAP)).collect();
    let said = last(&said, if typed.is_some() { OPEN_ROWS } else { ROWS }).to_vec();
    Laid { top: typed_y - APART - ROW * said.len() as i32, said, typed, typed_y }
}

/// The lines' box in the frame, their edge included; empty with none.
pub fn area(assets: &ShellAssets, talk: &Talk, place: Place) -> Rect {
    let plain = Plain(assets);
    let laid = lay(&plain, talk, place);
    let wide = laid.said.iter().map(|r| SWATCH + GAP + plain.width(&r.text.chars().collect::<Vec<_>>())).max();
    let (wide, foot) = match laid.typed {
        Some(_) => (WIDTH, place.foot),
        None => (wide.unwrap_or(0), laid.typed_y - APART),
    };
    if wide == 0 { Rect::new(0, 0, 0, 0) } else { Rect::new(place.left + LEFT - 2, laid.top - 6, wide + 4, foot - laid.top + 6) }
}

pub fn draw_lines(canvas: &mut Canvas, pen: &Pen, talk: &Talk, ink: u8, place: Place) {
    // `Chat_Frame` sets `DAT_005AEA40`: no emboss. [V]
    let (pen, plain, x) = (&pen.flat(), Plain(pen.assets), place.left + LEFT);
    let Laid { said, top, typed, typed_y } = lay(&plain, talk, place);
    for (i, row) in said.iter().enumerate() {
        let y = top + ROW * i as i32;
        edged(ink, |(dx, dy), ink| {
            swatch(canvas, pen, row.shield, (x + dx, y + dy, SWATCH), ink);
            plain.draw(canvas, pen, (x + dx + SWATCH + GAP, y + dy), &row.text, ink);
        });
    }
    if let Some((insert, typed)) = &typed {
        edged(ink, |(dx, dy), ink| draw_typed(canvas, pen, &plain, typed, *insert, (x + dx, typed_y + dy), ink));
    }
}

/// `[D]` `Chat_Frame` draws the text alone. The bar is ours, 2 wide in overwrite and 1 in insert;
/// it does not blink, so an empty line always shows it.
fn draw_typed(canvas: &mut Canvas, pen: &Pen, plain: &Plain, typed: &Typed, insert: bool, (x, y): (i32, i32), ink: u8) {
    plain.draw(canvas, pen, (x, y), SAY, ink);
    for (i, row) in typed.rows.iter().enumerate() {
        plain.draw(canvas, pen, (x + SAY_W, y + ROW * i as i32), row, ink);
    }
    canvas.fill_rect(x, y + ROW * (typed.rows.len() as i32 - 1) + RULE, WIDTH, 1, ink);
    let (row, at) = typed.caret;
    canvas.fill_rect(x + SAY_W + at, y + ROW * row as i32 - 2, 2 - insert as i32, CARET_H, ink);
}
