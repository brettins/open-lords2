//! C260: a network game waits for a dropped player (C262: or a silent one). Every seat sees who and why; the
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
    selected: usize,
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

    /// C359 `[D]`: the heading face has no room for four names; [`NetWaitScreen::text`] says them.
    pub fn heading(ctx: &Ctx) -> &'static str {
        match ctx.game.net.waiting.len() + ctx.game.net.quiet.len() {
            0 | 1 => "Waiting for a player",
            _ => "Waiting for players",
        }
    }

    /// C262: a silent seat still has its connection, so it is waited for until it answers.
    pub fn text(ctx: &Ctx) -> String {
        let net = &ctx.game.net;
        let host = super::lobby::host_name(net).unwrap_or_else(|| "The host".to_string());
        let mut said = Vec::new();
        if !net.waiting.is_empty() {
            said.push(format!("{} lost the connection.", names(&net.waiting)));
        }
        if !net.quiet.is_empty() {
            said.push(format!("Nothing has arrived from {} for a few seconds.", names(&net.quiet)));
        }
        let until = match (net.waiting.is_empty(), net.hosting) {
            (true, _) => "they answer",
            (false, true) => "they join again with the same code or address",
            (false, false) => "they join again",
        };
        said.push(match net.hosting || net.quiet.contains(&host) {
            true => format!("The game is paused until {until}."),
            false => format!("The game is paused until {until}, or {host} lets the computer play."),
        });
        said.join(" ")
    }

    pub fn layout(ctx: &Ctx) -> ChoiceBox {
        ChoiceBox::new(ctx, &NetWaitScreen::text(ctx), NetWaitScreen::answers(ctx).len())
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

/// C359 `[D]`: "A, B and C".
fn names(who: &[String]) -> String {
    match who {
        [first @ .., last] if !first.is_empty() => format!("{} and {last}", first.join(", ")),
        _ => who.concat(),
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
                    self.selected = i;
                }
                Transition::Stay
            }
            Event::KeyDown(Key::Up) | Event::KeyDown(Key::Down) => {
                self.selected = (self.selected + 1) % n;
                Transition::Stay
            }
            Event::KeyDown(Key::Enter) => self.press(ctx, self.selected.min(n - 1)),
            _ => Transition::Stay,
        }
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let labels: Vec<_> = NetWaitScreen::answers(ctx).iter().map(|a| a.label()).collect();
        NetWaitScreen::layout(ctx).draw(ctx, canvas, NetWaitScreen::heading(ctx), &labels, self.selected);
    }
}
