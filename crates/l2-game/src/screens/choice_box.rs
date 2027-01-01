//! C345, C359: the leave box (C257), the waiting box (C260) and the stopped box (C240), laid out as the diplomacy menu's list
//! `[V]` (`Diplo_DrawScreen` `0x00416CF3`): a heading, and in one inset a label and an arrow a row.
//! `[D]` ours: the text or names under the heading, the width, the height that follows the text.

use l2_view::Canvas;

use crate::input::{Event, Rect};
use crate::screen::Ctx;
use crate::screens::diplomacy::{
    menu_arrow_right, menu_label_y, menu_row_step, menu_widget, MENU_FRAME, MENU_INSET_X, MENU_INSET_Y, MENU_LABEL_X,
};
use crate::shell::{font, Pen, BOX_SET};

/// `[D]` 0x16 cells, x 64..416, centred in the map's 480 pixels.
const COLS: i32 = 0x16;
const X: i32 = 0x40;
const Y: i32 = 0x70;
const HEAD_DY: i32 = 0x14;
/// `[D]` C468: 9 or 10 pixels from the top roll to the letters, from them to the inset, and from it to the bottom roll.
const EVEN_HEAD_DY: i32 = 0x19;
const EVEN_LIST_DY: i32 = 0x39;
const TEXT_DY: i32 = 0x30;
pub const INSET_DX: i32 = 0x18;
const GAP: i32 = 10;
const NAME_PAD: i32 = 8;
/// `[D]` the face has blank rows under its letters, so a name goes this much lower: midway between one with a descender and one without.
const NAME_DY: i32 = 2;
const NAME_STEP: i32 = 20;
const FOOT: i32 = 0x18;
const LABEL_DX: i32 = MENU_LABEL_X - MENU_INSET_X;
/// `[D]` C359: the diplomacy menu leaves more room under its last arrow than over its first; ours sit midway.
const ROW_DY: i32 = 7;
pub const TEXT_W: i32 = COLS * 16 - 2 * INSET_DX;

pub struct ChoiceBox {
    lines: Vec<String>,
    names: bool,
    even: bool,
    step: i32,
    rows: usize,
}

impl ChoiceBox {
    pub fn new(ctx: &Ctx, text: &str, rows: usize) -> ChoiceBox {
        let pen = Pen::for_screen(ctx);
        ChoiceBox { lines: pen.wrap(text, TEXT_W), names: false, even: false, step: pen.line_step(), rows }
    }

    /// C359 `[D]`: `names` a line each, in an inset of their own ([`Pen::player_name`]).
    pub fn of_names(names: Vec<String>, rows: usize) -> ChoiceBox {
        ChoiceBox { lines: names, names: true, even: false, step: NAME_STEP, rows }
    }

    /// C468 `[D]`: even gaps round the heading; `text` when there is something to add.
    pub fn question(ctx: &Ctx, text: &str, rows: usize) -> ChoiceBox {
        let text = ChoiceBox::new(ctx, text, rows);
        ChoiceBox { lines: text.lines.into_iter().filter(|l| !l.is_empty()).collect(), even: true, ..text }
    }

    fn head_dy(&self) -> i32 {
        if self.even { EVEN_HEAD_DY } else { HEAD_DY }
    }

    fn text_dy(&self) -> i32 {
        self.head_dy() + TEXT_DY - HEAD_DY
    }

    fn text_h(&self) -> i32 {
        self.lines.len() as i32 * self.step
    }

    pub fn names_box(&self) -> Option<Rect> {
        self.names.then(|| Rect::new(X + INSET_DX, Y + TEXT_DY + 4, TEXT_W, self.text_h() + 2 * NAME_PAD))
    }

    /// `[D]` 8 pixels past the last row, as `Diplo_DrawScreen`'s 0xD0 for four; its 0xA0 for three and
    /// 0x130 for six are literals 2 taller and 4 shorter.
    pub fn list(&self) -> Rect {
        let y = match self.names_box() {
            Some(b) => b.y + b.h + GAP,
            None if self.even && self.lines.is_empty() => Y + EVEN_LIST_DY,
            None => Y + self.text_dy() + self.text_h() + GAP,
        };
        Rect::new(X + INSET_DX, y, TEXT_W, self.rows as i32 * menu_row_step() + 8)
    }

    fn arrow(&self, i: usize) -> Rect {
        let (w, inset) = (menu_widget(i), self.list());
        Rect::new(inset.x + inset.w - menu_arrow_right(), inset.y + w.y - MENU_INSET_Y + ROW_DY, w.w, w.h)
    }

    pub fn window(&self) -> (i32, i32, i32, i32) {
        let i = self.list();
        (X, Y, COLS, (i.y + i.h + FOOT - Y + 15) / 16)
    }

    /// `[D]` a whole row answers, label and arrow; the original's answers on the arrow.
    pub fn rects(&self) -> Vec<Rect> {
        let i = self.list();
        let row = |a: Rect| Rect::new(i.x + LABEL_DX, a.y, i.w - LABEL_DX, a.h);
        (0..self.rows).map(|k| row(self.arrow(k))).collect()
    }

    /// C359 `[V]`: a click alone answers; `App_WndProc` (`0x004B29BE`) has no key for a list or a question.
    pub fn answer(&self, event: Event) -> Option<usize> {
        let Event::Click { x, y } = event else { return None };
        self.rects().iter().position(|r| r.contains(x, y))
    }

    pub fn draw(&self, ctx: &Ctx, canvas: &mut Canvas, heading: &str, labels: &[&str]) {
        let pen = Pen::for_screen(ctx);
        let (x, y, cols, rows) = self.window();
        pen.window(canvas, x, y, cols, rows, BOX_SET);
        pen.heading(canvas, x + INSET_DX, y + self.head_dy(), heading, font::TEXT);
        let names = self.names_box();
        if let Some(b) = names {
            pen.inset(canvas, b);
        }
        for (i, l) in self.lines.iter().enumerate() {
            let down = i as i32 * self.step;
            match names {
                Some(b) => pen.player_name(canvas, b.x + LABEL_DX, b.y + NAME_PAD + NAME_DY + down, l, b.w - 2 * LABEL_DX, font::TEXT),
                None => {
                    pen.body(canvas, x + INSET_DX, y + self.text_dy() + down, l, font::TEXT);
                }
            }
        }
        let list = self.list();
        pen.inset(canvas, list);
        for (i, label) in labels.iter().enumerate() {
            let a = self.arrow(i);
            if !pen.system_frame(canvas, MENU_FRAME, a.x, a.y) {
                crate::widget::frame(canvas, a, ctx.assets.ink.border);
            }
            pen.body(canvas, list.x + LABEL_DX, list.y + menu_label_y(i) - MENU_INSET_Y + ROW_DY, label, font::TEXT);
        }
    }
}
