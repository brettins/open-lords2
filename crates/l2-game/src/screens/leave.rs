//! C257: leaving a network game. A joiner's *Leave game* hands its realm to the
//! computer, or in a battle is waited for (C388); the host's *End game for all* offers a save first. The box is
//! [`super::choice_box`] (C345, `Diplo_DrawScreen` `0x00416CF3`). `[D]` the words are ours.
//! `[V]` `FUN_0043441C`'s yes goes to the title page only on the old Sierra service
//! (`DAT_00568464`: `Net_LeaveGameChecked`, `g_screenId = 0x1F; g_setupPage = 1`); otherwise,
//! DirectPlay included, it quits. `[D]` a joiner's yes goes to the title page. C342 `[D]`: the
//! host's goes to the room.

use l2_view::Canvas;

use crate::input::{Event, Key, Rect};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::choice_box::ChoiceBox;
use crate::screens::setup::SetupPage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leaving {
    Leave,
    /// C342: the game is over, or the host ends it for everyone; the session becomes the room.
    ToRoom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    SaveAndEnd,
    EndWithoutSaving,
    Leave,
    Back,
}

impl Choice {
    pub fn label(self) -> &'static str {
        match self {
            Choice::SaveAndEnd => "Save, then end the game",
            Choice::EndWithoutSaving => "End without saving",
            Choice::Leave => "Leave the game",
            Choice::Back => "Back to the game",
        }
    }
}

pub struct LeaveScreen {
    selected: usize,
    redraw: bool,
}

impl LeaveScreen {
    pub fn new() -> LeaveScreen {
        LeaveScreen { selected: 0, redraw: true }
    }

    pub fn choices(ctx: &Ctx) -> Vec<Choice> {
        if ctx.game.net.hosting {
            vec![Choice::SaveAndEnd, Choice::EndWithoutSaving, Choice::Back]
        } else {
            vec![Choice::Leave, Choice::Back]
        }
    }

    pub fn lines(ctx: &Ctx) -> [&'static str; 2] {
        if ctx.game.net.hosting {
            ["End the game?", "Everyone goes back to the lobby."]
        } else if crate::turn::battle_waits_for(ctx.game, ctx.game.player) {
            // C388.
            ["Leave the game?", "The battle will wait for you."]
        } else {
            ["Leave the game?", "The computer will play your realm."]
        }
    }

    pub fn layout(ctx: &Ctx) -> ChoiceBox {
        ChoiceBox::new(ctx, LeaveScreen::lines(ctx)[1], LeaveScreen::choices(ctx).len())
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
        Choice::Back => return Transition::Pop,
        Choice::Leave => {
            ctx.game.leaving = Some(Leaving::Leave);
            return to_front_end(ctx);
        }
        Choice::EndWithoutSaving => {}
        Choice::SaveAndEnd => {
            let name = save_name(ctx.game);
            if let Err(e) = crate::saves::write(&name, ctx.game) {
                eprintln!("save before ending: {e}");
            }
        }
    }
    to_room(ctx)
}

/// C342: the room over the title page. `net::end_session` turns the session into it between
/// ticks; until then the lobby screen must not read `Phase::Started` and open the map.
pub fn to_room(ctx: &mut Ctx) -> Transition {
    ctx.game.leaving = Some(Leaving::ToRoom);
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

/// `[D]` C262: "net", the season and the year, narrow enough for one column of the
/// load list (`SaveLoad_DrawStatus` `0x004149EC`, columns `0x78` apart).
pub fn save_name(game: &crate::Game) -> String {
    let season: String = crate::screens::map::season_name(game.kingdom.season).chars().take(3).collect();
    let name = format!("net {season} {}", game.kingdom.year);
    if crate::saves::is_valid_name(&name) { name } else { "net game".into() }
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
        let choices = LeaveScreen::choices(ctx);
        let n = choices.len();
        self.redraw = true;
        match event {
            Event::KeyDown(Key::Escape) | Event::RightClick { .. } => Transition::Pop,
            Event::KeyDown(Key::Up) => {
                self.selected = (self.selected + n - 1) % n;
                Transition::Stay
            }
            Event::KeyDown(Key::Down) => {
                self.selected = (self.selected + 1) % n;
                Transition::Stay
            }
            Event::KeyDown(Key::Enter) => self.press(choices[self.selected.min(n - 1)], ctx),
            Event::Pointer { x, y } => {
                if let Some(i) = LeaveScreen::rects(ctx).iter().position(|r| r.contains(x, y)) {
                    self.selected = i;
                }
                Transition::Stay
            }
            Event::Click { x, y } => match LeaveScreen::rects(ctx).iter().position(|r| r.contains(x, y)) {
                Some(i) => self.press(choices[i], ctx),
                None => Transition::Stay,
            },
            _ => Transition::Stay,
        }
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let labels: Vec<_> = LeaveScreen::choices(ctx).iter().map(|c| c.label()).collect();
        LeaveScreen::layout(ctx).draw(ctx, canvas, LeaveScreen::lines(ctx)[0], &labels, self.selected);
    }
}
