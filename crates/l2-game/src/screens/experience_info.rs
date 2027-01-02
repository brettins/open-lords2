//! [D] C477, ours: *More info* on the Classic or Enhanced page: what differs, then every fix, in the bugs page's own words.
//! Parchment ahead of a game, as `FUN_0042150B` (`0x0042150B`) opens its file list over the skirmish page.

use l2_view::canvas::Clip;
use l2_view::chrome::system;
use l2_view::Canvas;

use super::{GAP, PLAIN, RIM};
use crate::game::Experience;
use crate::input::{Event, Key, Rect, WHEEL_LINES};
use crate::press::{Press, Widget};
use crate::screen::Ctx;
use crate::screens::help::BOX;
use crate::screens::lobby::draw::{pens_over, storybook};
use crate::screens::options::{
    draw_quirk_tip, fine_k, quirk_changes_play, quirk_enhanced, quirk_fine, quirk_items, quirk_lay, quirk_rows, quirk_summary, quirk_tip_text,
    quirk_words, tip_y, QuirkItem, QuirkRow, QUIRK_ROW_H, TIP_PAD,
};
use crate::screens::saveload::draw_widget;
use crate::screens::saveload::list::{draw_rail, grip_on, rail_between, rail_step, scrolled, ARROW};
use crate::screens::setup::SetupPage;
use crate::shell::{self, font, Pen};

/// `Gateway.256` has no parchment; this page's palette does.
pub const PAGE: SetupPage = SetupPage::SkirmishFile;
const LEFT: i32 = BOX.0 + RIM + GAP;
const RIGHT: i32 = BOX.0 + BOX.2 * 16 - RIM - GAP;
const NAMES_Y: i32 = BOX.1 + RIM + GAP;
const FOOT: i32 = BOX.1 + BOX.3 * 16 - RIM - GAP;
pub const LIST: Rect = Rect::new(LEFT, NAMES_Y + 32, RIGHT - LEFT - ARROW - 8, FOOT - NAMES_Y - 32);
pub const UP: Rect = Rect::new(RIGHT - ARROW, LIST.y, ARROW, ARROW);
/// `Ui_OkButton` (`0x0040D1BC`), the bottom right corner.
pub const OK: Rect = Rect::new(RIGHT - ARROW, FOOT - ARROW, ARROW, ARROW);
pub const DOWN: Rect = Rect::new(RIGHT - ARROW, OK.y - GAP - ARROW, ARROW, ARROW);
pub const RAIL: Rect = rail_between(UP, DOWN);
const PAD: i32 = 6;
const COL_W: i32 = 104;
const COL: [i32; 2] = [LIST.x + LIST.w - 2 * COL_W, LIST.x + LIST.w - COL_W];

#[derive(Debug, Clone)]
pub enum Line {
    Gap,
    Head(String),
    /// C477: the words, in Classic, in Enhanced; a bug's own lines name it.
    Row([String; 3], Option<QuirkRow>),
}

pub struct Info {
    lines: Vec<Line>,
    /// #276: as the bugs page is.
    fine: bool,
    top: usize,
    at: Option<(i32, i32)>,
    press: Press,
}

impl Info {
    pub fn new(ctx: &Ctx) -> Info {
        let fine = quirk_fine(ctx.assets);
        Info { lines: lines(&Pen::for_screen(ctx), fine), fine, top: 0, at: None, press: Press::new() }
    }

    /// #276: the window's size picks the layout; the line at the top stays near it.
    pub fn fit(&mut self, ctx: &Ctx) {
        let fine = quirk_fine(ctx.assets);
        if fine != self.fine {
            let was = self.top * 100 / self.lines.len();
            (self.fine, self.lines) = (fine, lines(&Pen::for_screen(ctx), fine));
            self.top = was * self.lines.len() / 100;
        }
        self.scroll(0);
    }

    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    pub fn top(&self) -> usize {
        self.top
    }

    fn pitch(&self) -> i32 {
        if self.fine { quirk_lay(true).pitch } else { QUIRK_ROW_H + 2 }
    }

    pub fn view(&self) -> usize {
        ((LIST.h - 8) / self.pitch()) as usize
    }

    fn row(&self, slot: usize) -> Rect {
        let y = LIST.y + (LIST.h - self.view() as i32 * self.pitch()) / 2;
        Rect::new(LIST.x, y + slot as i32 * self.pitch(), LIST.w, self.pitch())
    }

    /// C477: the bug pointed at, and all its lines in view.
    pub fn pointed(&self) -> Option<(QuirkRow, Rect)> {
        let (x, y) = self.at?;
        let of = |slot: usize| match self.lines.get(self.top + slot) {
            Some(Line::Row(_, Some(bug))) => Some(*bug),
            _ => None,
        };
        let bug = (0..self.view()).find(|s| self.row(*s).contains(x, y)).and_then(of)?;
        let mut all = (0..self.view()).filter(|s| of(*s).is_some_and(|b| b.home == bug.home));
        let first = self.row(all.next()?);
        Some((bug, Rect { h: first.h * (1 + all.count() as i32), ..first }))
    }

    fn scroll(&mut self, by: i32) {
        self.top = scrolled(self.top, by, self.lines.len(), self.view());
    }

    fn grip(&self) -> Rect {
        grip_on(RAIL, self.view(), self.top, self.lines.len())
    }

    fn widgets() -> [Widget; 2] {
        [UP, DOWN].map(|r| Widget::new(r, crate::arm!("ours/more-info-scroll", Repeat)))
    }

    fn fire(&mut self, arrow: usize) {
        self.scroll(if arrow == 0 { -1 } else { 1 });
    }

    pub fn take_clicks(&mut self) -> u8 {
        self.press.take_clicks()
    }

    pub fn tick(&mut self, pulses: &mut l2_view::pulses::Pulses) -> bool {
        for arrow in self.press.tick(pulses) {
            self.fire(arrow);
        }
        self.press.take_redraw()
    }

    /// C477: true when it closes.
    pub fn handle(&mut self, event: Event) -> bool {
        if let Some(arrow) = self.press.event(&Info::widgets(), event) {
            self.fire(arrow);
            return false;
        }
        match event {
            // arm: ours/more-info-close key
            Event::KeyDown(Key::Escape) | Event::RightClick { .. } => return true,
            // `Ui_OkButtonClicked` (`0x0040E7E4`).
            // arm: ours/more-info-ok left-release
            Event::Release { x, y } => return OK.contains(x, y),
            // arm: ours/more-info-keys key
            Event::KeyDown(k @ (Key::Up | Key::Down)) => self.scroll(if k == Key::Up { -1 } else { 1 }),
            // arm: ours/more-info-wheel wheel
            Event::Wheel(by) => self.scroll(-WHEEL_LINES * by),
            Event::Pointer { x, y } => self.at = Some((x, y)),
            Event::PointerLeft => self.at = None,
            // arm: ours/more-info-rail left-press
            Event::Click { x, y } | Event::DoubleClick { x, y } if RAIL.contains(x, y) => {
                self.scroll(rail_step(self.grip(), y, self.view()));
            }
            _ => {}
        }
        false
    }

    pub fn draw(&self, ctx: &Ctx, canvas: &mut Canvas) {
        let pens = pens_over(ctx, font::SHADOW);
        let pen = &pens.body;
        pen.window(canvas, BOX.0, BOX.1, BOX.2, BOX.3, shell::BOX_SET);
        for e in Experience::ALL {
            storybook(canvas, &pens, COL[e as usize], NAMES_Y, COL_W, e.name(), font::TEXT);
        }
        pen.outline(canvas, LIST.x, LIST.y, LIST.w, LIST.h, font::TEXT);
        for (i, (r, frame)) in [(UP, system::SCROLL_UP), (DOWN, system::SCROLL_DOWN)].into_iter().enumerate() {
            draw_widget(ctx, canvas, false, r, frame + usize::from(self.press.is_pressed(i)));
        }
        draw_rail(canvas, pen, RAIL, self.grip());
        pen.ok_button(canvas, OK.x, OK.y, 0);

        let area = Clip::new(LIST.x + 1, LIST.y + 1, LIST.x + LIST.w - 1, LIST.y + LIST.h - 1);
        if self.fine {
            canvas.fine_seed(area);
            self.draw_lines(canvas.fine_plane(), &pen.flat());
            canvas.fine_claim(area);
        } else {
            self.draw_lines(canvas, &pen.flat());
        }
    }

    fn draw_lines(&self, on: &mut Canvas, pen: &Pen) {
        let k = fine_k(self.fine);
        let (left, right) = ((LIST.x + PAD) * k, (LIST.x + LIST.w - PAD) * k);
        let pointed = self.pointed();
        if let Some((_, r)) = pointed {
            shell::inset_rect(on, left - 4, r.y * k, right - left + 8, r.h * k);
        }
        for (slot, line) in self.lines.iter().skip(self.top).take(self.view()).enumerate() {
            let r = self.row(slot);
            let y = r.y * k + (r.h * k - QUIRK_ROW_H) / 2;
            match line {
                Line::Gap => {}
                Line::Head(s) => {
                    let end = pen.text_in(PLAIN, on, left, y, s, font::TEXT);
                    on.fill_rect(end + 6, y + 6, right - end - 6, 1, font::TEXT);
                }
                Line::Row(cells, _) => {
                    for (i, s) in cells.iter().enumerate() {
                        let x = if i == 0 { left } else { COL[i - 1] * k + (COL_W * k - pen.width_in(PLAIN, s)) / 2 };
                        pen.text_in(PLAIN, on, x, y, s, font::TEXT);
                    }
                }
            }
        }
        if let Some((bug, row)) = pointed {
            let (w, h, lines) = quirk_tip_text(&quirk_words(bug), pen, (COL[0] - LIST.x) * k - 2 * TIP_PAD);
            let y = tip_y(row.y * k, (row.y + row.h) * k, h, (LIST.y + LIST.h) * k);
            draw_quirk_tip(on, pen, Rect::new(left + 12, y, w, h), &lines, k);
        }
    }
}

fn lines(pen: &Pen, fine: bool) -> Vec<Line> {
    let k = fine_k(fine);
    let room = [(COL[0] - LIST.x - PAD) * k - 8, COL_W * k - 4, COL_W * k - 4];
    let row = |lines: &mut Vec<Line>, cells: [&str; 3], of: Option<QuirkRow>| {
        let cut: [Vec<String>; 3] = std::array::from_fn(|i| pen.wrap_in(PLAIN, cells[i], room[i]));
        for n in 0..cut.iter().map(Vec::len).max().unwrap_or(0) {
            lines.push(Line::Row(std::array::from_fn(|i| cut[i].get(n).cloned().unwrap_or_default()), of));
        }
    };
    let rows = quirk_rows();
    let enhanced: Vec<QuirkRow> = rows.iter().copied().filter(|r| quirk_changes_play(*r) && quirk_enhanced(*r)).collect();
    let plain = rows.iter().filter(|r| !quirk_changes_play(**r)).count();

    let mut out = vec![Line::Head("Screen and controls".into())];
    Experience::DIFFERENT.into_iter().for_each(|cells| row(&mut out, cells, None));
    out.extend([Line::Gap, Line::Head(format!("{} rules fixed only in Enhanced", enhanced.len()))]);
    enhanced.into_iter().for_each(|r| row(&mut out, [quirk_summary(r), "Kept", "Fixed"], Some(r)));
    out.extend([Line::Gap, Line::Head(format!("{plain} bugs fixed in both"))]);
    let mut first = true;
    for item in quirk_items() {
        match item {
            QuirkItem::Heading(l2_kingdom::Section::RuleChanges) => break,
            QuirkItem::Heading(section) => {
                if !std::mem::take(&mut first) {
                    out.push(Line::Gap);
                }
                out.push(Line::Head(section.heading().into()));
            }
            QuirkItem::Bug(i) => row(&mut out, [quirk_summary(rows[i]), "Fixed", "Fixed"], Some(rows[i])),
        }
    }
    out
}

#[cfg(test)]
#[path = "experience_info_tests.rs"]
mod tests;
