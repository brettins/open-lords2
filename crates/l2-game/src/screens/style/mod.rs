//! [D] ours, #133, C301: Classic or Enhanced. No original. The first start asks once, before the
//! intro; the title page's plate and the Options drop-down open the panel. The box and the pair of
//! buttons are the expansion chooser's, setup pages 5 and 6 (`FUN_00403EE4(0x6E, 0x74, 0xA4, 0x18)`),
//! and the text under them is the no-CD page's body text (page 10). The words are ours: no
//! `L2.eng` group names this screen.

mod draw;
pub use draw::*;

use l2_view::Canvas;

use crate::game::{Part, Style};
use crate::input::{Event, Key, Rect};
use crate::press::{Press, Widget};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::options::Page;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// A new install's first start.
    First,
    /// The first start after an upgrade: a third button keeps the rows as they are.
    Upgrade,
    /// The panel, from the Options drop-down: the Options panels' box.
    Panel,
    /// The panel, from the title page: the front end's box, in the title page's palette.
    FrontPanel,
}

impl Mode {
    pub fn is_panel(self) -> bool {
        matches!(self, Mode::Panel | Mode::FrontPanel)
    }
}

/// A panel row: a preset's part, or the button to the original's bugs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Part(Part),
    OriginalBugs,
}

pub const ROWS: [Row; 6] = [
    Row::Part(Part::Wide),
    Row::Part(Part::SharpText),
    Row::Part(Part::BattleZoom),
    Row::Part(Part::ModernControls),
    Row::Part(Part::BattleFixes),
    Row::OriginalBugs,
];

pub struct StyleScreen {
    mode: Mode,
    /// First start: the button Enter takes. Enhanced (1) to begin with, as the maintainer chose.
    selected: usize,
    /// Panel: a preset clicked over Custom rows, waiting for the second click.
    pending: Option<Style>,
    press: Press,
    redraw: bool,
}

impl StyleScreen {
    pub fn new(mode: Mode) -> StyleScreen {
        // [D] #133: Enhanced lit for a new install; an upgrade's Enter keeps what it had.
        let selected = if mode == Mode::Upgrade { 2 } else { 1 };
        StyleScreen { mode, selected, pending: None, press: Press::new(), redraw: true }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn pending(&self) -> Option<Style> {
        self.pending
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The buttons, left to right then the keep button: Classic, Enhanced, Keep.
    pub fn buttons(&self) -> Vec<Rect> {
        let y = if self.mode.is_panel() { PANEL_PAIR_Y } else { FIRST_PAIR_Y };
        let mut v: Vec<Rect> = PAIR_X.iter().map(|&x| Rect::new(x, y, PAIR_W, BUTTON_H)).collect();
        if self.mode == Mode::Upgrade {
            v.push(KEEP);
        }
        v
    }

    pub fn row_hit(&self, i: usize) -> Rect {
        row_rect(i, self.mode == Mode::FrontPanel)
    }

    pub fn ok_hit(&self) -> Rect {
        ok_rect(self.mode == Mode::FrontPanel)
    }

    fn widgets(&self) -> Vec<Widget> {
        if !self.mode.is_panel() {
            return Vec::new();
        }
        (0..ROWS.len()).map(|i| Widget::new(self.row_hit(i), crate::arm!("ours/style-row", Delayed))).collect()
    }

    fn pick(&mut self, button: usize, ctx: &mut Ctx) -> Transition {
        let style = match button {
            0 => Style::Classic,
            1 => Style::Enhanced,
            _ => {
                ctx.game.prefs.style_chosen = true;
                return Transition::Pop;
            }
        };
        if self.mode.is_panel() {
            let custom = Style::of(&ctx.game.prefs).is_none();
            if custom && self.pending != Some(style) {
                self.pending = Some(style);
                return Transition::Stay;
            }
        }
        self.pending = None;
        style.apply(&mut ctx.game.prefs);
        if self.mode.is_panel() { Transition::Stay } else { Transition::Pop }
    }

    fn fire(&mut self, i: usize, ctx: &mut Ctx) -> Transition {
        self.pending = None;
        match ROWS.get(i) {
            Some(Row::Part(part)) => {
                let on = part.get(&ctx.game.prefs);
                part.set(&mut ctx.game.prefs, !on);
                Transition::Stay
            }
            Some(Row::OriginalBugs) => Transition::Push(ScreenId::Options(Page::Quirks)),
            None => Transition::Stay,
        }
    }
}

impl Screen for StyleScreen {
    fn id(&self) -> ScreenId {
        ScreenId::Style(self.mode)
    }

    fn title(&self, _ctx: &Ctx) -> String {
        "Classic or Enhanced".into()
    }

    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Centred
    }

    /// [D] #133: `Gateway.pl8`'s palette over the front end; in a game, the screen's beneath.
    fn palette(&self) -> Option<&'static str> {
        (self.mode != Mode::Panel).then(|| crate::screens::setup::SetupPage::Title.palette())
    }

    fn take_clicks(&mut self) -> u8 {
        self.press.take_clicks()
    }

    fn take_redraw(&mut self) -> bool {
        core::mem::take(&mut self.redraw) | self.press.take_redraw()
    }

    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        for i in self.press.tick(&mut ctx.game.pulses) {
            self.redraw = true;
            let t = self.fire(i, ctx);
            if t != Transition::Stay {
                return t;
            }
        }
        Transition::Stay
    }

    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        self.redraw = true;
        let buttons = self.buttons();
        let n = buttons.len();
        match event {
            // First start: leaving without a pick asks again next start.
            Event::KeyDown(Key::Escape) | Event::RightClick { .. } => Transition::Pop,
            Event::KeyDown(Key::Left | Key::Up) if !self.mode.is_panel() => {
                self.selected = (self.selected + n - 1) % n;
                Transition::Stay
            }
            Event::KeyDown(Key::Right | Key::Down) if !self.mode.is_panel() => {
                self.selected = (self.selected + 1) % n;
                Transition::Stay
            }
            Event::KeyDown(Key::Enter) if !self.mode.is_panel() => self.pick(self.selected, ctx),
            Event::Pointer { x, y } => {
                self.press.event(&self.widgets(), event);
                if let Some(i) = buttons.iter().position(|r| r.contains(x, y)) {
                    self.selected = i;
                }
                Transition::Stay
            }
            Event::PointerLeft => {
                self.press.event(&self.widgets(), event);
                Transition::Stay
            }
            // arm: ours/style-ok left-release
            Event::Release { x, y } => {
                self.press.event(&self.widgets(), event);
                if self.mode.is_panel() && self.ok_hit().contains(x, y) {
                    return Transition::Pop;
                }
                Transition::Stay
            }
            // arm: ours/style-pick left-press
            Event::Click { x, y } => {
                if let Some(i) = buttons.iter().position(|r| r.contains(x, y)) {
                    return self.pick(i, ctx);
                }
                let _ = self.press.event(&self.widgets(), event);
                Transition::Stay
            }
            _ => Transition::Stay,
        }
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        draw::paint(self, ctx, canvas);
    }
}

impl StyleScreen {
    pub fn is_pressed(&self, i: usize) -> bool {
        self.press.is_pressed(i)
    }
}

#[cfg(test)]
mod tests;
