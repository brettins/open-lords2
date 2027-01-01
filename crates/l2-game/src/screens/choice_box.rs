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
/// `[V]` a capital of `Fntl2_22.pl8` inks its first row, and `Ui_DrawText` (`0x00402637`) embosses one above.
const CAPS_DY: i32 = HEAD_DY - 1;
const TEXT_DY: i32 = 0x30;
const NAMES_DY: i32 = TEXT_DY + 4;
/// `[D]` C468: with no text, 9 or 10 pixels from the heading's letters to the list.
const BARE_DY: i32 = HEAD_DY + 0x20;
/// `[V]` `Panels.pl8` frames 208 to 231: the rolls' thin edge lines are row 14 and the last cell's row 0; clear parchment lies between.
pub(crate) const ROLL: (i32, i32) = (15, 16);
/// `[D]` the least parchment over the heading and under the list.
const EDGE: i32 = 9;
pub const INSET_DX: i32 = 0x18;
/// `[D]` even, so that what is spare is even and halves.
const GAP: i32 = 10;
const NAME_PAD: i32 = 8;
/// `[D]` the face has blank rows under its letters, so a name goes this much lower: midway between one with a descender and one without.
const NAME_DY: i32 = 2;
const NAME_STEP: i32 = 20;
const LABEL_DX: i32 = MENU_LABEL_X - MENU_INSET_X;
/// `[D]` C359: the diplomacy menu leaves more room under its last arrow than over its first; ours sit midway.
const ROW_DY: i32 = 7;
pub const TEXT_W: i32 = COLS * 16 - 2 * INSET_DX;

pub struct ChoiceBox {
    lines: Vec<String>,
    names: bool,
    step: i32,
    rows: usize,
}

impl ChoiceBox {
    /// `text` may be empty.
    pub fn new(ctx: &Ctx, text: &str, rows: usize) -> ChoiceBox {
        let pen = Pen::for_screen(ctx);
        let lines = pen.wrap(text, TEXT_W).into_iter().filter(|l| !l.is_empty()).collect();
        ChoiceBox { lines, names: false, step: pen.line_step(), rows }
    }

    /// C359 `[D]`: `names` a line each, in an inset of their own ([`Pen::player_name`]).
    pub fn of_names(names: Vec<String>, rows: usize) -> ChoiceBox {
        ChoiceBox { lines: names, names: true, step: NAME_STEP, rows }
    }

    fn text_h(&self) -> i32 {
        self.lines.len() as i32 * self.step
    }

    /// The heading's first inked row to the list frame's last.
    fn content_h(&self) -> i32 {
        self.list_dy() - CAPS_DY + self.list_h()
    }

    fn names_h(&self) -> i32 {
        self.text_h() + 2 * NAME_PAD
    }

    fn list_dy(&self) -> i32 {
        match (self.names, self.lines.is_empty()) {
            (true, _) => NAMES_DY + self.names_h() + GAP,
            (false, true) => BARE_DY,
            (false, false) => TEXT_DY + self.text_h() + GAP,
        }
    }

    fn list_h(&self) -> i32 {
        self.rows as i32 * menu_row_step() + 8
    }

    fn cells(&self) -> i32 {
        (ROLL.0 + ROLL.1 + 2 * EDGE + self.content_h() + 15) / 16
    }

    /// `[D]` the window grows by 16, so what is spare goes half over the heading and half under the list.
    fn top(&self) -> i32 {
        let spare = self.cells() * 16 - ROLL.0 - ROLL.1 - self.content_h();
        Y + ROLL.0 + spare / 2 - CAPS_DY
    }

    /// The first line's top, for text without a names box.
    pub fn text_y(&self) -> i32 {
        self.top() + TEXT_DY
    }

    pub fn names_box(&self) -> Option<Rect> {
        self.names.then(|| Rect::new(X + INSET_DX, self.top() + NAMES_DY, TEXT_W, self.names_h()))
    }

    /// `[D]` 8 pixels past the last row, as `Diplo_DrawScreen`'s 0xD0 for four; its 0xA0 for three and
    /// 0x130 for six are literals 2 taller and 4 shorter.
    pub fn list(&self) -> Rect {
        Rect::new(X + INSET_DX, self.top() + self.list_dy(), TEXT_W, self.list_h())
    }

    fn arrow(&self, i: usize) -> Rect {
        let (w, inset) = (menu_widget(i), self.list());
        Rect::new(inset.x + inset.w - menu_arrow_right(), inset.y + w.y - MENU_INSET_Y + ROW_DY, w.w, w.h)
    }

    pub fn window(&self) -> (i32, i32, i32, i32) {
        (X, Y, COLS, self.cells())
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
        pen.heading(canvas, x + INSET_DX, self.top() + HEAD_DY, heading, font::TEXT);
        let names = self.names_box();
        if let Some(b) = names {
            pen.inset(canvas, b);
        }
        for (i, l) in self.lines.iter().enumerate() {
            let down = i as i32 * self.step;
            match names {
                Some(b) => pen.player_name(canvas, b.x + LABEL_DX, b.y + NAME_PAD + NAME_DY + down, l, b.w - 2 * LABEL_DX, font::TEXT),
                None => {
                    pen.body(canvas, x + INSET_DX, self.text_y() + down, l, font::TEXT);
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
