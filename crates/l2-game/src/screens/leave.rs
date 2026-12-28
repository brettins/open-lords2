//! C257: leaving a network game. A joiner's *Leave game* hands its realm to the
//! computer; the host's *End game for all* offers a save first. The box is
//! the diplomacy menu's list (`Diplo_DrawScreen` `0x00416CF3`): a heading, and in one inset a
//! label and an arrow a row. `[D]` ours (C345): the words, the line under the heading, the width.
//! `[V]` `FUN_0043441C`'s yes goes to the title page only on the old Sierra service
//! (`DAT_00568464`: `Net_LeaveGameChecked`, `g_screenId = 0x1F; g_setupPage = 1`); otherwise,
//! DirectPlay included, it quits. `[D]` a joiner's yes goes to the title page. C342 `[D]`: the
//! host's goes to the room.

use l2_view::Canvas;

use crate::input::{Event, Key, Rect};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::diplomacy::{
    menu_label_y, menu_widget, MENU_FRAME, MENU_INSET_W, MENU_INSET_X, MENU_INSET_Y, MENU_LABEL_X,
};
use crate::screens::setup::SetupPage;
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

/// `[D]` 8 pixels past the last row, as `Diplo_DrawScreen`'s 0xD0 for four; its 0xA0 for three and
/// 0x130 for six are literals 2 taller and 4 shorter.
fn inset(n: i32) -> Rect {
    let step = menu_widget(1).y - menu_widget(0).y;
    Rect::new(X + INSET_DX, Y + INSET_DY, COLS * 16 - 2 * INSET_DX, n * step + 8)
}

/// Row `i`'s arrow, as `menu_widget` stands in the diplomacy inset.
fn arrow(i: usize, inset: Rect) -> Rect {
    let w = menu_widget(i);
    let right = MENU_INSET_X + MENU_INSET_W - w.x;
    Rect::new(inset.x + inset.w - right, inset.y + w.y - MENU_INSET_Y, w.w, w.h)
}

/// `[D]` ours: the boxes grow with their text, so rows step by the font's own height.
pub(super) fn line(ctx: &Ctx) -> i32 {
    ctx.assets.shell.body.as_ref().map_or(10, |f| f.line)
}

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
        } else {
            ["Leave the game?", "The computer will play your realm."]
        }
    }

    pub fn window(ctx: &Ctx) -> (i32, i32, i32, i32) {
        let i = inset(LeaveScreen::choices(ctx).len() as i32);
        (X, Y, COLS, (i.y + i.h + FOOT - Y + 15) / 16)
    }

    /// `[D]` a whole row answers, label and arrow; the original's answers on the arrow.
    pub fn rects(ctx: &Ctx) -> Vec<Rect> {
        let n = LeaveScreen::choices(ctx).len();
        let i = inset(n as i32);
        (0..n).map(|k| Rect::new(i.x + LABEL_DX, arrow(k, i).y, i.w - LABEL_DX, arrow(k, i).h)).collect()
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
    crate::net::restore_own(ctx.game);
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
        let pen = Pen::for_screen(ctx);
        let (x, y, cols, rows) = LeaveScreen::window(ctx);
        pen.window(canvas, x, y, cols, rows, BOX_SET);
        let [heading, under] = LeaveScreen::lines(ctx);
        pen.heading(canvas, x + INSET_DX, y + HEAD_DY, heading, font::TEXT);
        pen.body(canvas, x + INSET_DX, y + TEXT_DY, under, font::TEXT);
        let choices = LeaveScreen::choices(ctx);
        let list = inset(choices.len() as i32);
        pen.inset(canvas, list);
        for (i, c) in choices.iter().enumerate() {
            let a = arrow(i, list);
            if !pen.system_frame(canvas, MENU_FRAME, a.x, a.y) {
                crate::widget::frame(canvas, a, ctx.assets.ink.border);
            }
            let ink = if i == self.selected { font::HIGHLIGHT } else { font::TEXT };
            pen.body(canvas, list.x + LABEL_DX, list.y + menu_label_y(i) - MENU_INSET_Y, c.label(), ink);
        }
    }
}
