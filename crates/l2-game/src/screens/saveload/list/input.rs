//! C410: the mouse and the keys. The two hands and the two arrows are `g_saveLoadWidgets`' four
//! handlers (`0x004DDD78`) at our places; the rest is ours.

use super::*;
use crate::input::{Event, Key};
use crate::press::Widget;
use crate::screens::saveload::helpers;
use crate::text::FontMetrics;

impl SaveList {
    fn widgets(&self) -> Vec<Widget> {
        let hands = if self.ask.is_some() { [ASK_YES, ASK_NO] } else { [YES, NO] };
        let at = [hands[0], hands[1], up_box(self.mode), down_box()];
        let mut w = helpers::widgets((0, 0));
        w.iter_mut().zip(at).for_each(|(w, r)| *w = Widget::new(r, w.kind));
        w[..if self.ask.is_some() { 2 } else { 4 }].to_vec()
    }

    fn row_at(&self, x: i32, y: i32) -> Option<usize> {
        (0..self.page()).find(|&i| row_box(self.mode, i).contains(x, y)).map(|i| self.top + i).filter(|&i| i < self.rows.len())
    }

    fn fire(&mut self, widget: usize) -> Answer {
        // Widget_Test 0x0040DA1E re-tests the rectangle before a held widget repeats (00400000.c:7571) [V]. [D] A
        // hand's rectangle moves with the question, so one press answers once.
        if widget < 2 {
            self.press.release();
        }
        match (widget, self.ask) {
            (0, Some(_)) => self.yes(),
            (1, Some(_)) => {
                self.ask = None;
                Answer::Stay
            }
            (0, None) => self.go(),
            (1, None) => Answer::Close,
            (2, None) => {
                self.scroll(-1);
                Answer::Stay
            }
            (_, None) => {
                self.scroll(1);
                Answer::Stay
            }
            _ => Answer::Stay,
        }
    }

    pub fn take_clicks(&mut self) -> u8 {
        self.press.take_clicks()
    }

    pub fn tick(&mut self, ctx: &mut Ctx) -> Answer {
        self.name.tick();
        let mut answer = Answer::Stay;
        for w in self.press.tick(&mut ctx.game.pulses) {
            answer = self.fire(w);
            if answer != Answer::Stay {
                break;
            }
        }
        self.read_shown(ctx);
        answer
    }

    pub fn event(&mut self, event: Event, ctx: &mut Ctx) -> Answer {
        let asked = self.ask;
        let answer = self.answer(event, ctx);
        // Widget_Test 0x0040DA1E takes a held button onto the widget it reaches [V]. [D] Not onto a question it opened.
        if self.ask != asked {
            self.press.release();
        }
        if self.mode == Mode::Save {
            self.selected = self.named(self.name.text().trim());
        }
        self.read_shown(ctx);
        answer
    }

    fn answer(&mut self, event: Event, ctx: &Ctx) -> Answer {
        let m = FontMetrics::of(&ctx.assets.shell);
        match event {
            // arm: ours/saves-close key
            Event::KeyDown(Key::Escape) | Event::RightClick { .. } => {
                return if self.ask.take().is_some() { Answer::Stay } else { Answer::Close };
            }
            // arm: ours/saves-enter key
            Event::KeyDown(Key::Enter) => return if self.ask.is_some() { self.yes() } else { self.go() },
            Event::Click { x, y } | Event::DoubleClick { x, y } => return self.click(event, x, y, &m),
            Event::Pointer { x, y } => {
                self.pointed = self.row_at(x, y).filter(|_| self.ask.is_none());
                if self.selecting {
                    self.name.drag_to(x - NAME_BOX.x - EDGE - PAD, &m);
                }
            }
            Event::PointerLeft => self.pointed = None,
            Event::Release { .. } => self.selecting = false,
            _ if self.ask.is_some() => return Answer::Stay,
            // arm: ours/saves-wheel wheel
            Event::Wheel(by) => self.scroll(-crate::input::WHEEL_LINES * by),
            // arm: ours/saves-up-down key
            Event::KeyDown(k @ (Key::Up | Key::Down)) => self.step(if k == Key::Up { -1 } else { 1 }),
            // arm: ours/saves-delete-key key
            Event::KeyDown(Key::Delete) if self.mode == Mode::Load => {
                self.ask = self.selected.filter(|&i| !self.rows[i].entry.original).map(Ask::Delete);
            }
            _ if self.mode == Mode::Save => {
                self.name.event(event, &m);
            }
            _ => {}
        }
        let _ = self.press.event(&self.widgets(), event);
        Answer::Stay
    }

    fn step(&mut self, by: i32) {
        if self.rows.is_empty() {
            return;
        }
        let last = self.rows.len() as i32 - 1;
        let to = self.selected.map_or(0, |i| (i as i32 + by).clamp(0, last)) as usize;
        self.choose(to);
    }

    /// Saving, a row's name goes in the box, as `FUN_0043400B` (`0x0043400B`) puts it.
    fn choose(&mut self, i: usize) {
        self.select(i);
        if self.mode == Mode::Save {
            self.name.seed_selected(&self.rows[i].entry.name);
        }
    }

    fn click(&mut self, event: Event, x: i32, y: i32, m: &FontMetrics) -> Answer {
        // [D] C410: the second press of a double click is the bin's, not an answer.
        if self.ask.is_some() && matches!(event, Event::DoubleClick { .. }) {
            return Answer::Stay;
        }
        if let Some(w) = self.press.event(&self.widgets(), event) {
            return self.fire(w);
        }
        if self.ask.is_some() {
            return Answer::Stay;
        }
        // arm: ours/saves-name-select left-press
        if self.mode == Mode::Save && NAME_BOX.contains(x, y) {
            if matches!(event, Event::DoubleClick { .. }) {
                self.name.select_all();
            } else {
                self.name.press_at(x - NAME_BOX.x - EDGE - PAD, m);
                self.selecting = true;
            }
            return Answer::Stay;
        }
        // arm: ours/saves-rail left-press
        if self.max_top() > 0 && rail_box(self.mode).contains(x, y) {
            let grip = grip_box(self.mode, self.top, self.rows.len());
            let page = self.page() as i32;
            self.scroll(if y < grip.y { -page } else if y >= grip.y + grip.h { page } else { 0 });
            return Answer::Stay;
        }
        let Some(i) = self.row_at(x, y) else { return Answer::Stay };
        // arm: ours/saves-bin left-press
        if !self.rows[i].entry.original && bin_box(row_box(self.mode, i - self.top)).contains(x, y) {
            if self.mode == Mode::Load {
                self.select(i);
            }
            self.ask = Some(Ask::Delete(i));
            return Answer::Stay;
        }
        self.choose(i);
        // arm: ours/saves-double-click double-click
        if matches!(event, Event::DoubleClick { .. }) { self.go() } else { Answer::Stay }
    }
}
