//! C257: leaving a network game hands the player's realm to the computer, the host's too (C403); in a
//! battle the game waits for the player (C388).
//! The box is [`super::choice_box`] (C345, `Diplo_DrawScreen` `0x00416CF3`). `[D]` the words are ours.
//! `[V]` `FUN_0043441C`'s yes goes to the title page only on the old Sierra service
//! (`DAT_00568464`: `Net_LeaveGameChecked`, `g_screenId = 0x1F; g_setupPage = 1`); otherwise,
//! DirectPlay included, it quits. `[D]` ours goes to the title page.

use l2_view::Canvas;

use crate::input::{Event, Key, Rect};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::choice_box::ChoiceBox;
use crate::screens::setup::SetupPage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leaving {
    Leave,
    /// C342: a joiner answers the stopped box.
    ToRoom,
    /// C342: this seat's own game is over. C402: a defeated host's runs on for the others.
    Over,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Leave,
    Back,
}

impl Choice {
    pub fn label(self) -> &'static str {
        match self {
            Choice::Leave => "Leave the game",
            Choice::Back => "Back to the game",
        }
    }
}

pub struct LeaveScreen {
    redraw: bool,
}

impl LeaveScreen {
    pub fn new() -> LeaveScreen {
        LeaveScreen { redraw: true }
    }

    pub const CHOICES: [Choice; 2] = [Choice::Leave, Choice::Back];

    pub fn lines(ctx: &Ctx) -> [&'static str; 2] {
        // C388.
        let waits = crate::turn::battle_waits_for(ctx.game, ctx.game.player);
        ["Leave the game?", if waits { "The battle will wait for you." } else { "The computer will play your realm." }]
    }

    pub fn layout(ctx: &Ctx) -> ChoiceBox {
        ChoiceBox::new(ctx, LeaveScreen::lines(ctx)[1], LeaveScreen::CHOICES.len())
    }

    pub fn rects(ctx: &Ctx) -> Vec<Rect> {
        LeaveScreen::layout(ctx).rects()
    }

    fn press(&mut self, choice: Choice, ctx: &mut Ctx) -> Transition {
        carry_out(choice, ctx)
    }
}

/// C257's answers; C260's waiting box gives the same ones.
pub fn carry_out(choice: Choice, ctx: &mut Ctx) -> Transition {
    match choice {
        Choice::Back => Transition::Pop,
        Choice::Leave => {
            ctx.game.leaving = Some(Leaving::Leave);
            to_front_end(ctx)
        }
    }
}

/// C342: the room over the title page. `net::end_session` turns the session into it between
/// ticks; until then the lobby screen must not read `Phase::Started` and open the map.
pub fn to_room(ctx: &mut Ctx, why: Leaving) -> Transition {
    ctx.game.leaving = Some(why);
    ctx.game.net.phase = crate::net::Phase::Lobby;
    to_front_end(ctx);
    Transition::OverTitle(ScreenId::Lobby)
}

/// `FUN_0043441C`'s `g_screenId = 0x1F` writes over a tip's `0x27`, so no tip host
/// follows the player to the title (`Tips::unhost`); it seated over it and took every click.
pub fn to_front_end(ctx: &mut Ctx) -> Transition {
    // #300: a game carried on alone is left here; the player's own fixes are the page's again.
    // C388: under a session `net::end_session` does it; a tick run after it here is a desync on the host.
    if ctx.game.leaving.is_none() {
        crate::net::restore_own(ctx.game);
    }
    ctx.game.tips.unhost();
    Transition::Goto(ScreenId::Setup(SetupPage::Title))
}

impl Default for LeaveScreen {
    fn default() -> LeaveScreen {
        LeaveScreen::new()
    }
}

impl Screen for LeaveScreen {
    fn id(&self) -> ScreenId {
        ScreenId::Leave
    }

    fn title(&self, _ctx: &Ctx) -> String {
        "Leave the game".into()
    }

    /// #81, C296 `[D]`: centred on the original's map area, so on the widened one.
    /// At 640 `Centred` and `Inherit` are the same origin.
    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Centred
    }

    fn take_redraw(&mut self) -> bool {
        core::mem::take(&mut self.redraw)
    }

    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        self.redraw = true;
        if let Event::KeyDown(Key::Escape) | Event::RightClick { .. } = event {
            return Transition::Pop;
        }
        match LeaveScreen::layout(ctx).answer(event) {
            Some(i) => self.press(LeaveScreen::CHOICES[i], ctx),
            None => Transition::Stay,
        }
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let labels: Vec<_> = LeaveScreen::CHOICES.iter().map(|c| c.label()).collect();
        LeaveScreen::layout(ctx).draw(ctx, canvas, LeaveScreen::lines(ctx)[0], &labels);
    }
}
