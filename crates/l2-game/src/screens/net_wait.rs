//! C260: a network game waits for a dropped player (C262: or a silent one). Every seat sees the names; the
//! host's way on is *Let the computer play*, a joiner's is to leave. `[D]` ours:
//! `L2.eng` has no group for it (C243). The box is [`super::choice_box`] (C359,
//! `Diplo_DrawScreen` `0x00416CF3`); the screen takes every event,
//! Escape too, and `Machine::keep_halt_on_top` holds it over anything opened under it.

use l2_view::Canvas;

use crate::input::{Event, Key, Rect};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::choice_box::ChoiceBox;
use crate::screens::leave::{carry_out, Choice};

pub const COMPUTER: &str = "Let the computer play";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    ComputerPlays,
    Then(Choice),
}

impl Answer {
    pub fn label(self) -> &'static str {
        match self {
            Answer::ComputerPlays => COMPUTER,
            Answer::Then(c) => c.label(),
        }
    }
}

#[derive(Default)]
pub struct NetWaitScreen {
    /// `[D]` C386: none until a key or the pointer picks one, so an Enter meant for the chat answers nothing.
    selected: Option<usize>,
}

impl NetWaitScreen {
    pub fn new() -> NetWaitScreen {
        NetWaitScreen::default()
    }

    /// `[D]` the host keeps the game or ends it; a joiner can only go.
    pub fn answers(ctx: &Ctx) -> Vec<Answer> {
        if ctx.game.net.hosting {
            vec![Answer::ComputerPlays, Answer::Then(Choice::SaveAndEnd)]
        } else {
            vec![Answer::Then(Choice::Leave)]
        }
    }

    /// C359 `[D]`: the heading face has no room for four names; [`NetWaitScreen::names`] lists them.
    pub fn heading(ctx: &Ctx) -> &'static str {
        match ctx.game.net.waiting.len() + ctx.game.net.quiet.len() {
            0 | 1 => "Waiting for a player",
            _ => "Waiting for players",
        }
    }

    /// C359 `[D]`: the lost seats, then the silent ones (C262), a line each.
    pub fn names(ctx: &Ctx) -> Vec<String> {
        ctx.game.net.waiting.iter().chain(&ctx.game.net.quiet).cloned().collect()
    }

    pub fn layout(ctx: &Ctx) -> ChoiceBox {
        ChoiceBox::of_names(NetWaitScreen::names(ctx), NetWaitScreen::answers(ctx).len())
    }

    pub fn buttons(ctx: &Ctx) -> Vec<Rect> {
        NetWaitScreen::layout(ctx).rects()
    }

    fn press(&mut self, ctx: &mut Ctx, i: usize) -> Transition {
        match NetWaitScreen::answers(ctx).get(i) {
            Some(Answer::ComputerPlays) => {
                ctx.game.net.computer_plays = true;
                Transition::Stay
            }
            Some(Answer::Then(c)) => carry_out(*c, ctx),
            None => Transition::Stay,
        }
    }
}

impl Screen for NetWaitScreen {
    fn id(&self) -> ScreenId {
        ScreenId::NetWait
    }

    fn title(&self, ctx: &Ctx) -> String {
        NetWaitScreen::heading(ctx).into()
    }

    /// #81, C296 `[D]`: centred on the original's map area, so on the
    /// widened one. At 640 `Centred` and `Inherit` are the same origin.
    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Centred
    }

    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        let n = NetWaitScreen::answers(ctx).len();
        match event {
            Event::Click { x, y } => match NetWaitScreen::buttons(ctx).iter().position(|r| r.contains(x, y)) {
                Some(i) => self.press(ctx, i),
                None => Transition::Stay,
            },
            Event::Pointer { x, y } => {
                if let Some(i) = NetWaitScreen::buttons(ctx).iter().position(|r| r.contains(x, y)) {
                    self.selected = Some(i);
                }
                Transition::Stay
            }
            Event::KeyDown(Key::Up) | Event::KeyDown(Key::Down) => {
                self.selected = Some(self.selected.map_or(0, |i| (i + 1) % n));
                Transition::Stay
            }
            Event::KeyDown(Key::Enter) => self.selected.map_or(Transition::Stay, |i| self.press(ctx, i.min(n - 1))),
            _ => Transition::Stay,
        }
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let labels: Vec<_> = NetWaitScreen::answers(ctx).iter().map(|a| a.label()).collect();
        NetWaitScreen::layout(ctx).draw(ctx, canvas, NetWaitScreen::heading(ctx), &labels, self.selected.unwrap_or(usize::MAX));
    }
}
