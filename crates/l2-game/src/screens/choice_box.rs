//! C345, C359: the leave box (C257) and the waiting box (C260), laid out as the diplomacy menu's list
//! `[V]` (`Diplo_DrawScreen` `0x00416CF3`): a heading, and in one inset a label and an arrow a row.
//! `[D]` ours: the body text under the heading, the width, the height that follows the text.

use l2_view::Canvas;

use crate::input::Rect;
use crate::screen::Ctx;
use crate::screens::diplomacy::{
    menu_label_y, menu_widget, MENU_FRAME, MENU_INSET_W, MENU_INSET_X, MENU_INSET_Y, MENU_LABEL_X,
};
use crate::shell::{font, Pen, BOX_SET};

/// `[D]` 0x16 cells, x 64..416, centred in the map's 480 pixels.
const COLS: i32 = 0x16;
const X: i32 = 0x40;
const Y: i32 = 0x70;
const HEAD_DY: i32 = 0x14;
const TEXT_DY: i32 = 0x30;
const INSET_DX: i32 = 0x18;
const INSET_DY: i32 = 0x4A;
const FOOT: i32 = 0x18;
const LABEL_DX: i32 = MENU_LABEL_X - MENU_INSET_X;
pub const TEXT_W: i32 = COLS * 16 - 2 * INSET_DX;

pub struct ChoiceBox {
    text: Vec<String>,
    more: i32,
    rows: usize,
}

impl ChoiceBox {
    pub fn new(ctx: &Ctx, text: Vec<String>, rows: usize) -> ChoiceBox {
        let pen = Pen::for_screen(ctx);
        let tall: i32 = text.iter().map(|t| pen.wrapped_height(t, TEXT_W)).sum();
        ChoiceBox { text, more: (tall - pen.line_step()).max(0), rows }
    }

    /// `[D]` 8 pixels past the last row, as `Diplo_DrawScreen`'s 0xD0 for four; its 0xA0 for three and
    /// 0x130 for six are literals 2 taller and 4 shorter.
    fn inset(&self) -> Rect {
        let step = menu_widget(1).y - menu_widget(0).y;
        Rect::new(X + INSET_DX, Y + INSET_DY + self.more, TEXT_W, self.rows as i32 * step + 8)
    }

    fn arrow(&self, i: usize) -> Rect {
        let (w, inset) = (menu_widget(i), self.inset());
        let right = MENU_INSET_X + MENU_INSET_W - w.x;
        Rect::new(inset.x + inset.w - right, inset.y + w.y - MENU_INSET_Y, w.w, w.h)
    }

    pub fn window(&self) -> (i32, i32, i32, i32) {
        let i = self.inset();
        (X, Y, COLS, (i.y + i.h + FOOT - Y + 15) / 16)
    }

    /// `[D]` a whole row answers, label and arrow; the original's answers on the arrow.
    pub fn rects(&self) -> Vec<Rect> {
        let i = self.inset();
        let row = |a: Rect| Rect::new(i.x + LABEL_DX, a.y, i.w - LABEL_DX, a.h);
        (0..self.rows).map(|k| row(self.arrow(k))).collect()
    }

    pub fn draw(&self, ctx: &Ctx, canvas: &mut Canvas, heading: &str, labels: &[&str], selected: usize) {
        let pen = Pen::for_screen(ctx);
        let (x, y, cols, rows) = self.window();
        pen.window(canvas, x, y, cols, rows, BOX_SET);
        pen.heading(canvas, x + INSET_DX, y + HEAD_DY, heading, font::TEXT);
        let mut text_y = y + TEXT_DY;
        for t in &self.text {
            text_y += pen.body_wrapped(canvas, x + INSET_DX, text_y, TEXT_W, t, font::TEXT);
        }
        let list = self.inset();
        pen.inset(canvas, list);
        for (i, label) in labels.iter().enumerate() {
            let a = self.arrow(i);
            if !pen.system_frame(canvas, MENU_FRAME, a.x, a.y) {
                crate::widget::frame(canvas, a, ctx.assets.ink.border);
            }
            let ink = if i == selected { font::HIGHLIGHT } else { font::TEXT };
            pen.body(canvas, list.x + LABEL_DX, list.y + menu_label_y(i) - MENU_INSET_Y, label, ink);
        }
    }
}
