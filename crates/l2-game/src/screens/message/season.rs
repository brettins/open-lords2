//! [D] C451, ours: the season's letters about your counties on one scroll, drawn as the original's diplomacy
//! list, `Diplo_DrawScreen` (`0x00416CF3`): one inset, body lettering, `System.pl8` frame 64 on each row.

use l2_view::chrome::system;
use l2_view::Canvas;

use super::render::{county_name, label};
use crate::input::Rect;
use crate::message::{self, Frame, Row};
use crate::press::{Press, Widget};
use crate::screen::Ctx;
use crate::screens::diplomacy::{menu_widget, MENU_FRAME, MENU_INSET_W, MENU_INSET_X};
use crate::screens::map::{CANVAS_H, TOP_BAR};
use crate::screens::saveload::draw_widget;
use crate::shell::{font, Pen};

const X: i32 = 8;
const COLS: i32 = 29;
/// `FUN_0040328E` (`0x0040328E`): 16 a line [V], and the window's cell.
const LINE: i32 = 16;
/// [D] C451: six rows of one or two letters; more would pass the screen's bottom.
const BODY_MAX: i32 = 320;
/// From the scroll's top to the inset, and from the inset to the scroll's bottom. [D] 9 clear pixels over and
/// under the heading and the OK button; the diplomacy list's heading has 11.
const TOP: i32 = 0x37;
const BELOW: i32 = 0x37;

/// `g_diploWidgets` (`0x004DD940`): rows 50 apart, their arrows 32 square [V].
fn row_step() -> i32 {
    menu_widget(1).y - menu_widget(0).y
}

pub struct Layout {
    pub frame: Frame,
    inset: Rect,
    pub rows: Vec<(i32, i32)>,
    first: usize,
    scrolls: bool,
}

fn row_h(row: &Row) -> i32 {
    (LINE * row.letters.len() as i32 + 18).clamp(row_step(), BODY_MAX)
}

fn fitting(rows: &[Row], first: usize) -> usize {
    let mut used = 0;
    rows[first..].iter().take_while(|r| { used += row_h(r); used <= BODY_MAX }).count()
}

fn last_first(rows: &[Row]) -> usize {
    (0..rows.len()).find(|&f| f + fitting(rows, f) >= rows.len()).unwrap_or(0)
}

pub fn layout(rows: &[Row], first: usize) -> Layout {
    let scrolls = last_first(rows) > 0;
    let first = first.min(last_first(rows));
    let shown = fitting(rows, first);
    let mut heights: Vec<i32> = rows[first..first + shown].iter().map(row_h).collect();
    if scrolls {
        // [D] C451: the rows share what the next one was too tall for.
        let spare = (BODY_MAX - heights.iter().sum::<i32>()) / shown as i32;
        heights.iter_mut().for_each(|h| *h += spare);
    }
    let body: i32 = if scrolls { BODY_MAX } else { heights.iter().sum() };
    let (w, h) = (COLS * LINE, (TOP + body + 8 + BELOW + LINE - 1) / LINE * LINE);
    let y = ((TOP_BAR + CANVAS_H - h) / 2).max(TOP_BAR + 2);
    let inset = Rect::new(X + 0x18, y + TOP, w - 0x30, h - TOP - BELOW);
    let mut at = inset.y + (inset.h - body) / 2;
    let rows = heights.into_iter().map(|h| { let top = at; at += h; (top, h) }).collect();
    Layout { frame: Frame { x: X, y, w, h }, inset, rows, first, scrolls }
}

impl Layout {
    pub fn arrow(&self, i: usize) -> Rect {
        let ((y, h), w) = (self.rows[i], menu_widget(0));
        let right = MENU_INSET_X + MENU_INSET_W - w.x;
        Rect::new(self.inset.x + self.inset.w - right, y + (h - w.h) / 2, w.w, w.h)
    }

    pub fn scroll_arrows(&self) -> [Rect; 2] {
        let y = self.inset.y + self.inset.h + 6;
        [-28, 4].map(|dx| Rect::new(self.frame.x + self.frame.w / 2 + dx, y, system::ARROW, system::ARROW))
    }

    /// The list's two arrows, kind 4 as `SaveLoad_Scroll` (`0x00434346`), then the rows' arrows, kind 5 as `g_diploWidgets`.
    /// The two come first: a held one keeps its number while the rows shown change.
    fn widgets(&self) -> Vec<Widget> {
        let scroll = crate::arm!("ours/season-list-scroll", Repeat);
        let visit = crate::arm!("ours/season-row-visits", Delayed);
        let [up, down] = self.scroll_arrows().map(|r| if self.scrolls { r } else { Rect::new(r.x, r.y, 0, 0) });
        let list = [Widget::new(up, scroll), Widget::new(down, scroll)];
        list.into_iter().chain((0..self.rows.len()).map(|i| Widget::new(self.arrow(i), visit))).collect()
    }
}

const LIST: usize = 2;

#[derive(Default)]
pub struct SeasonList {
    first: usize,
}

impl SeasonList {
    pub fn layout(&self, ctx: &Ctx) -> Layout {
        layout(&by_name(ctx), self.first)
    }

    pub fn press(&mut self, ctx: &mut Ctx, press: &mut Press, event: crate::input::Event) {
        let l = self.layout(ctx);
        if let Some(i) = press.event(&l.widgets(), event) {
            self.fire(ctx, &l, i);
        }
    }

    pub fn fire(&mut self, ctx: &mut Ctx, l: &Layout, widget: usize) {
        let rows = by_name(ctx);
        match widget {
            0 => self.first = l.first.saturating_sub(1),
            1 => self.first = (l.first + 1).min(last_first(&rows)),
            _ => {
                if let Some(row) = rows.get(l.first + widget - LIST) {
                    message::visit(ctx.game, row);
                }
            }
        }
    }

    pub fn draw(&self, pen: &Pen, ctx: &Ctx, canvas: &mut Canvas, press: &Press) {
        let rows = by_name(ctx);
        let l = layout(&rows, self.first);
        let f = l.frame;
        pen.window(canvas, f.x, f.y, f.w / 16, f.h / 16, crate::shell::BOX_SET);
        let k = &ctx.game.kingdom;
        let heading = format!("{}  {}", crate::screens::map::season_text(ctx.assets, k.season), k.year);
        pen.heading(canvas, f.x + 0x1C, f.y + 0x18, &heading, font::TEXT);
        pen.inset(canvas, l.inset);
        for (i, (row, &(y, h))) in rows[l.first..].iter().zip(&l.rows).enumerate() {
            let text = y + (h - LINE * row.letters.len() as i32) / 2 + 1;
            pen.body(canvas, l.inset.x + 8, text, &county_name(ctx, row.county), font::TEXT);
            for (n, r) in row.letters.iter().enumerate() {
                pen.body(canvas, l.inset.x + 0xAE, text + LINE * n as i32, &title(ctx, r), font::TEXT);
            }
            let a = l.arrow(i);
            draw_widget(ctx, canvas, false, a, MENU_FRAME + usize::from(press.is_pressed(LIST + i)));
        }
        if l.scrolls {
            for (i, (r, frame)) in l.scroll_arrows().into_iter().zip([system::SCROLL_UP, system::SCROLL_DOWN]).enumerate() {
                draw_widget(ctx, canvas, false, r, frame + usize::from(press.is_pressed(i)));
            }
        }
    }
}

fn by_name(ctx: &Ctx) -> Vec<Row> {
    let mut rows = ctx.game.season.rows();
    rows.sort_by_key(|r| county_name(ctx, r.county));
    rows
}

fn title(ctx: &Ctx, r: &message::Record) -> String {
    if message::still_sealed(ctx.game, r) {
        return ctx.assets.shell.text_or(message::ARRIVED_GROUP, 0, "A message has arrived.");
    }
    label(ctx, r.group)
}
