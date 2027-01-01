//! C345, C359: the leave box (C257), the waiting box (C260) and the stopped box (C240), laid out as the diplomacy menu's list
//! `[V]` (`Diplo_DrawScreen` `0x00416CF3`): a heading, and in one inset a label and an arrow a row.
//! `[D]` ours: the text or names under the heading, the width, the height that follows the text.

use l2_view::Canvas;

use crate::input::{Event, Key, Rect};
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
const GAP: i32 = 10;
const NAME_PAD: i32 = 8;
const NAME_STEP: i32 = 20;
const FOOT: i32 = 0x18;
const LABEL_DX: i32 = MENU_LABEL_X - MENU_INSET_X;
/// `[D]` C359: the arrow of the row the keys are on stands this much nearer its words; `System.pl8` 65, its pressed
/// frame, differs too little to show which row Enter answers.
pub const STEP: i32 = 14;
pub const TEXT_W: i32 = COLS * 16 - 2 * INSET_DX;

/// `[D]` C359: the row the arrow keys are on. None until one is pressed, so Enter answers no unseen row
/// (C386), and none again once the pointer moves: the original's menu marks no row `[I]`.
#[derive(Debug, Default)]
pub struct Pick(Option<usize>);

impl Pick {
    /// The row `event` answers.
    pub fn answer(&mut self, event: Event, rows: &[Rect]) -> Option<usize> {
        let n = rows.len();
        match event {
            Event::Click { x, y } => return rows.iter().position(|r| r.contains(x, y)),
            Event::KeyDown(Key::Enter) => return self.0.filter(|&i| i < n),
            Event::KeyDown(Key::Down) => self.0 = Some(self.0.map_or(0, |i| (i + 1) % n)),
            Event::KeyDown(Key::Up) => self.0 = Some(self.0.map_or(n - 1, |i| (i + n - 1) % n)),
            Event::Pointer { .. } => self.0 = None,
            _ => {}
        }
        None
    }
}

pub struct ChoiceBox {
    lines: Vec<String>,
    names: bool,
    step: i32,
    rows: usize,
}

impl ChoiceBox {
    pub fn new(ctx: &Ctx, text: &str, rows: usize) -> ChoiceBox {
        let pen = Pen::for_screen(ctx);
        ChoiceBox { lines: pen.wrap(text, TEXT_W), names: false, step: pen.line_step(), rows }
    }

    /// C359 `[D]`: `names` a line each, in an inset of their own ([`Pen::player_name`]).
    pub fn of_names(names: Vec<String>, rows: usize) -> ChoiceBox {
        ChoiceBox { lines: names, names: true, step: NAME_STEP, rows }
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
        let step = menu_widget(1).y - menu_widget(0).y;
        let y = self.names_box().map_or(Y + TEXT_DY + self.text_h(), |b| b.y + b.h) + GAP;
        Rect::new(X + INSET_DX, y, TEXT_W, self.rows as i32 * step + 8)
    }

    fn arrow(&self, i: usize) -> Rect {
        let (w, inset) = (menu_widget(i), self.list());
        let right = MENU_INSET_X + MENU_INSET_W - w.x;
        Rect::new(inset.x + inset.w - right, inset.y + w.y - MENU_INSET_Y, w.w, w.h)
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

    pub fn draw(&self, ctx: &Ctx, canvas: &mut Canvas, heading: &str, labels: &[&str], pick: &Pick) {
        let pen = Pen::for_screen(ctx);
        let (x, y, cols, rows) = self.window();
        pen.window(canvas, x, y, cols, rows, BOX_SET);
        pen.heading(canvas, x + INSET_DX, y + HEAD_DY, heading, font::TEXT);
        let names = self.names_box();
        if let Some(b) = names {
            pen.inset(canvas, b);
        }
        for (i, l) in self.lines.iter().enumerate() {
            let down = i as i32 * self.step;
            match names {
                Some(b) => pen.player_name(canvas, b.x + LABEL_DX, b.y + NAME_PAD + down, l, b.w - 2 * LABEL_DX, font::TEXT),
                None => {
                    pen.body(canvas, x + INSET_DX, y + TEXT_DY + down, l, font::TEXT);
                }
            }
        }
        let list = self.list();
        pen.inset(canvas, list);
        for (i, label) in labels.iter().enumerate() {
            let a = self.arrow(i);
            let a = Rect { x: a.x - if pick.0 == Some(i) { STEP } else { 0 }, ..a };
            if !pen.system_frame(canvas, MENU_FRAME, a.x, a.y) {
                crate::widget::frame(canvas, a, ctx.assets.ink.border);
            }
            pen.body(canvas, list.x + LABEL_DX, list.y + menu_label_y(i) - MENU_INSET_Y, label, font::TEXT);
        }
    }
}
