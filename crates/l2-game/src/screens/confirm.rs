//! `Ui_OpenConfirm` (`0x0040E6F2`) is four arguments — prompt index, `x`, `y`,
//! callback — and its body is `g_confirmPrompt = prompt; g_confirmX/Y = …;
//! g_confirmCallback = cb; g_screenId = 0x1E;` before `Screen_ConfirmBox`
//! (`0x0040CCFA`) paints. A screen of its own, so nothing under it runs: that
//! is why this is a screen here too, and not a flag on the map.
//!
//! * `Menu_Quit` (`0x004343F8`) — `Ui_OpenConfirm(0, 0xA0, 0xA0,
//!   FUN_0043441C)`, group 10 index 0, *"Exit the game?"*.
//!
//! * `Menu_NewGame` (`0x00433DBD`) — `Ui_OpenConfirm(1, 0xA0, 0xA0,
//!   FUN_00433DEB)`, group 10 index 1, *"Start a new game?"*.
//!
//! **What we do not build.** `FUN_0043441C`'s yes, read whole: a network game
//! is `Net_LeaveGameChecked(); g_screenId = 0x1F; g_setupPage = 1;` — out to
//! the front end. A single-player game counts `DAT_0053F644` up to three and,
//! for each of the first three exits, shows `lom.256` on screen `0x45`
//! (`FUN_004AF767`) before `g_quitRequest = 1`; the fourth is `g_quitRequest =
//! 3` with no picture. **Screen `0x45` and its counter are not built** — ours
//! quits on the yes, which is `g_quitRequest` without the send-off. Separately,
//! `ExitConfirm_Draw` (`0x00414790`) draws a second, three-line box — `L2.eng`
//! group 48, *"Exit the game?"* / *"Save the game and exit ?"* / *"Return to
//! the game ?"*, a `0x12 × 9` window at `(0x80, 0xA0)` with its lines at
//! `x 0x90`, `y 0xB8/0xE0/0x108`. **No caller reaches it** in the xref, and
//! neither quit path above leads to it; it is recorded here and left alone

use l2_view::Canvas;

use crate::input::{Event, Rect};
use crate::press::Press;
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::battlefield::{
    BOX_SET, CONFIRM_BOX, CONFIRM_COLS, CONFIRM_NO_FRAME, CONFIRM_ROWS, CONFIRM_WIDGETS,
    CONFIRM_YES_FRAME, GROUP_CONFIRM,
};
use crate::screens::setup::SetupPage;
use crate::shell::{font, Pen};

/// `L2.eng` group 10 index 0, *"Exit the game?"* — `Menu_Quit`'s prompt.
pub const QUIT_PROMPT: usize = 0;
/// `L2.eng` group 10 index 1, *"Start a new game?"* — `Menu_NewGame`'s.
pub const NEW_GAME_PROMPT: usize = 1;

const PROMPT_INSET: i32 = 0x20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// `Menu_Quit` → `FUN_0043441C`.
    Quit,
    /// `Menu_NewGame` → `FUN_00433DEB`.
    NewGame,
    /// `Battle_AutocalcButton` 0x0043BD67 → `FUN_0043BDCD`, 10/9.
    Autocalc,
    /// `Battle_RetreatButton` 0x0043BA29 on a siege → `FUN_0043BAF9`, 10/11 (`00430000.c:6746`).
    Surrender,
    /// `Battle_RetreatButton` 0x0043BA29 → `FUN_0043BB68`, 10/12 (`00430000.c:6743`).
    Retreat,
    /// Map_ConfirmMoveOrder 0x004A9252 → MoveOrder_ConfirmCombine 0x004A975D, 10/5 (`004a0000.c:3861`).
    Combine { unit: usize, dest: (u8, u8), into: usize },
    /// Panel_MoveButton 0x004371CE on a `+0x199` besieger → Map_BeginMoveSelection 0x0043723A, 10/13.
    LiftSiege { unit: usize },
    /// Map_ConfirmMoveOrder 0x004A9252 → MoveOrder_ConfirmGarrison 0x004A9372, 10/7 (`004a0000.c:3857`).
    Garrison { unit: usize, county: u8, dest: (u8, u8) },
    /// Map_ConfirmMoveOrder 0x004A9252 → MoveOrder_Confirm 0x004A983B, 10/4 (`004a0000.c:3869`).
    Slaughter { unit: usize, dest: (u8, u8), town: u8 },
    /// Map_ConfirmMoveOrder 0x004A9252 → MoveOrder_Confirm 0x004A983B, 10/10 (`004a0000.c:3865`).
    DestroyField { unit: usize, dest: (u8, u8), town: u8 },
    /// Map_ConfirmMoveOrder 0x004A9252 → MoveOrder_ConfirmSiege 0x004A960F, 10/8 (`:3853`).
    Siege { unit: usize, county: u8, dest: (u8, u8) },
}

impl Ask {
    /// The `L2.eng` group 10 index `Ui_OpenConfirm` was passed.
    pub fn prompt(self) -> usize {
        match self {
            Ask::Quit => QUIT_PROMPT,
            Ask::NewGame => NEW_GAME_PROMPT,
            Ask::Autocalc => 9,
            Ask::Surrender => 11,
            Ask::Retreat => 12,
            Ask::Combine { .. } => 5,
            Ask::LiftSiege { .. } => 13,
            Ask::Garrison { .. } => 7,
            Ask::Slaughter { .. } => 4,
            Ask::DestroyField { .. } => 10,
            Ask::Siege { .. } => 8,
        }
    }

    /// The battle's three, by the index its buttons pass `Ui_OpenConfirm`.
    pub fn battle(prompt: usize) -> Ask {
        match prompt {
            9 => Ask::Autocalc,
            11 => Ask::Surrender,
            _ => Ask::Retreat,
        }
    }

    /// Our transcription, for an install whose `L2.eng` has nothing at that
    /// index. `CLAUDE.md` rule 6: the group is the source, this is the
    /// fallback.
    fn ours(self) -> &'static str {
        match self {
            Ask::Quit => "Exit the game?",
            Ask::NewGame => "Start a new game?",
            Ask::Autocalc => "Autocalc battle?",
            Ask::Surrender => "Surrender castle?",
            Ask::Retreat => "Retreat from field?",
            Ask::Combine { .. } => "Combine armies?",
            Ask::LiftSiege { .. } => "Lift the siege?",
            Ask::Garrison { .. } => "Garrison castle?",
            Ask::Slaughter { .. } => "Slaughter villagers?",
            Ask::DestroyField { .. } => "Destroy field?",
            Ask::Siege { .. } => "Besiege castle?",
        }
    }
}

pub struct ConfirmScreen {
    ask: Ask,
    press: Press,
    redraw: bool,
    /// `Ui_OpenConfirm` speaks once, as it opens. Ours has no enter hook, so
    /// the first `update` is it.
    spoke: bool,
}

impl ConfirmScreen {
    pub fn new(ask: Ask) -> ConfirmScreen {
        ConfirmScreen { ask, press: Press::default(), redraw: true, spoke: false }
    }

    /// `Ui_ConfirmClicked` (`0x00434E1F`) is `g_confirmAnswer = g_uiHotspotId;
    /// (*g_confirmCallback)();` — index 0 is the thumb up, index 1 the thumb
    /// down.
    fn answer(&mut self, ctx: &mut Ctx, yes: bool) -> Transition {
        use crate::screens::map::garrison;
        match self.ask {
            Ask::Combine { unit, dest, into } => {
                return garrison::answer_combine(ctx, yes, unit, dest, into)
            }
            // Map_BeginMoveSelection 0x0043723A: `if (g_confirmAnswer == 0)` nothing, else the
            // move selection opens; the siege lifts only with the march (CNEW-garrison-lifecycle).
            Ask::LiftSiege { unit } => {
                if yes {
                    ctx.game.begin_move_order = Some(unit);
                }
                return Transition::Pop;
            }
            Ask::Garrison { unit, county, dest } => {
                return garrison::answer_garrison(ctx, yes, unit, county, dest)
            }
            Ask::Slaughter { unit, dest, town } | Ask::DestroyField { unit, dest, town } => {
                return garrison::answer_move(ctx, yes, unit, dest, town)
            }
            Ask::Siege { unit, county, dest } => {
                return garrison::answer_siege(ctx, yes, unit, county, dest)
            }
            _ => {}
        }
        if !yes {
            return Transition::Pop;
        }
        match self.ask {
            Ask::Quit => Transition::Quit,
            // FUN_0043BAF9 / FUN_0043BB68 / FUN_0043BDCD: `g_screenId = g_screenIdSaved;`, then on
            // yes `Battle_GiveUp` 0x0043BE65. [I] ours settles on the battlefield's next frame.
            // [V] Retreat/surrender's yes also writes `DAT_005653F4 = 1`/`2` (00430000.c:6783/6762):
            // xref touches finds it read only by NetCmd_Write_3E, as action 0x27's argument, which
            // NetAct_GiveUpDeferred 0x0044829F ignores; Battle_GiveUp does not read it. Not kept.
            // `DAT_00553ED8 = 1` on either answer is FUN_00423530's men-panel redraw count.
            Ask::Autocalc | Ask::Surrender | Ask::Retreat => {
                if let Some(live) = ctx.game.battle.as_deref_mut() {
                    live.confirm_autocalc();
                }
                Transition::Pop
            }
            // **Inferred.** `FUN_00433DEB`'s single-player yes is
            // `DAT_005C9274 = 1; DAT_005AEB8C = 0; FUN_004B11CE();` — the game
            // is torn down and the front end comes back. `FUN_004B11CE` is not
            // named, so which page it lands on is not established; ours is the
            // title page, the front end's own first.
            Ask::NewGame => Transition::Replace(ScreenId::Setup(SetupPage::Title)),
            _ => Transition::Pop,
        }
    }
}

impl Screen for ConfirmScreen {
    fn id(&self) -> ScreenId {
        ScreenId::Confirm(self.ask)
    }

    fn title(&self, _ctx: &Ctx) -> String {
        "Confirm - screen 0x1E".into()
    }

    fn is_overlay(&self) -> bool {
        true
    }

    /// C282: lords2-hd re-centres it. `[V]` all 14 `Ui_OpenConfirm` (`0x0040E6F2`) callers pass
    /// (0xA0, 0xA0): 004a0000.c:3853-3869, 00430000.c:1205, 1497, 4008, 4081, 6275, 6743, 6746, 6882.
    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Centred
    }

    // [V] Screen_HandleInput 0x004BA9C8 `004b0000.c:7311` runs Widget_Test over g_confirmWidgets; kind 5
    // plays Sound_RestartSlot(1) (`00400000.c:7627`), Press::press_delayed's click.
    fn take_clicks(&mut self) -> u8 {
        self.press.take_clicks()
    }

    fn handle(&mut self, event: Event, _ctx: &mut Ctx) -> Transition {
        let fired = self.press.event(&CONFIRM_WIDGETS, event);
        if fired.is_some() || self.press.busy() {
            self.redraw = true;
        }
        Transition::Stay
    }

    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        // `Ui_OpenConfirm` (`0x0040E6F2`) ends `FUN_004B36C0(prompt)` —
        // `Sound_PlayFile(g_msgVoiceS010 + prompt * 0x10, 1, 0)`, the group 10
        // index speaking itself. `docs/audio.json` filed this blocked on there
        // being no confirm screen to hang it on; this is that screen.
        //
        // sfx: FUN_004b36c0#1
        if !self.spoke {
            self.spoke = true;
            if let Some(&line) = crate::audio::names::speech::CONFIRM_PROMPT.get(self.ask.prompt())
            {
                ctx.game.spoken = (ctx.game.spoken.0.wrapping_add(1), line);
            }
        }
        if let Some(widget) = self.press.tick(&mut ctx.game.pulses).next() {
            self.redraw = true;
            return self.answer(ctx, widget == 0);
        }
        Transition::Stay
    }

    fn take_redraw(&mut self) -> bool {
        let r = self.redraw || self.press.take_redraw();
        self.redraw = false;
        r
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let p = Pen {
            assets: &ctx.assets.shell,
            ink: &ctx.assets.ink,
            chrome: ctx.assets.chrome.as_ref(),
            shadow: Some(font::SHADOW),
            caps: None,
        };
        p.window(canvas, CONFIRM_BOX.x, CONFIRM_BOX.y, CONFIRM_COLS, CONFIRM_ROWS, BOX_SET);
        // Rule 6: the player's own `L2.eng` group 10 says the words.
        // Screen_ConfirmBox 0x0040CCFA: `Eng_DrawString(10, g_confirmPrompt, …)` draws the group's bytes as
        // they are; the `to_uppercase` that stood here widened *"Exit the
        // game?"* past the box's own right edge at `0x90 + 14 * 16`.
        let from_eng = ctx.assets.shell.text(GROUP_CONFIRM, self.ask.prompt());
        let s =
            if from_eng.is_empty() { self.ask.ours().to_string() } else { from_eng.to_string() };
        p.body(canvas, CONFIRM_BOX.x + PROMPT_INSET, CONFIRM_BOX.y + PROMPT_INSET, &s, font::TEXT);
        draw_gauntlets(&p, canvas, ctx, &self.press);
    }
}

/// The two pictures of `g_confirmWidgets` (`0x004DD310`): frames 29 and 31,
/// `Widget_Draw` (`0x0040CFD2`) drawing `base + 1` while one is held.
fn draw_gauntlets(p: &Pen, canvas: &mut Canvas, ctx: &Ctx, press: &Press) {
    for (i, (w, label)) in CONFIRM_WIDGETS.iter().zip(["YES", "NO"]).enumerate() {
        let frame = if i == 0 { CONFIRM_YES_FRAME } else { CONFIRM_NO_FRAME };
        let frame = if press.is_pressed(i) { frame + 1 } else { frame };
        let drawn = p.chrome.is_some_and(|c| c.draw_system(canvas, frame, w.rect.x, w.rect.y));
        if !drawn {
            let r: Rect = w.rect;
            crate::widget::button(canvas, &ctx.assets.ink, r, label, false);
        }
    }
}
