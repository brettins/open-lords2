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
//! **What we do not build.** `FUN_0043441C`'s yes, read whole: a game on the
//! old Sierra service (`DAT_00568464`) is `Net_LeaveGameChecked(); g_screenId = 0x1F;
//! g_setupPage = 1;` — out to the front end. Any other game counts `DAT_0053F644` up to three and,
//! for each of the first three exits, shows `lom.256` on screen `0x45`
//! (`FUN_004AF767`) before `g_quitRequest = 1`; the fourth is `g_quitRequest =
//! 3` with no picture. **Screen `0x45` and its counter are not built** — Classic
//! quits on the yes, which is `g_quitRequest` without the send-off; Enhanced goes to the main menu (C468). Separately,
//! `ExitConfirm_Draw` (`0x00414790`) draws a second, three-line box — `L2.eng`
//! group 48, *"Exit the game?"* / *"Save the game and exit ?"* / *"Return to
//! the game ?"*, a `0x12 × 9` window at `(0x80, 0xA0)` with its lines at
//! `x 0x90`, `y 0xB8/0xE0/0x108`. **No caller reaches it** in the xref, and
//! neither quit path above leads to it; `exit_menu` (C468) follows its three lines

use l2_view::Canvas;

use crate::battlefield::BattleOp;
use crate::input::{Event, Rect};
use crate::press::{Press, Widget};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::battlefield::{
    CONFIRM_BOX, CONFIRM_COLS, CONFIRM_NO, CONFIRM_ROWS, CONFIRM_WIDGETS, CONFIRM_YES, GROUP_CONFIRM,
};
use crate::screens::saveload::{draw_hands, CANCEL, CONFIRM};
use crate::shell::{font, Pen, WINDOW_SHEET};

/// `L2.eng` group 10 index 0, *"Exit the game?"* — `Menu_Quit`'s prompt.
pub const QUIT_PROMPT: usize = 0;
/// `L2.eng` group 10 index 1, *"Start a new game?"* — `Menu_NewGame`'s.
pub const NEW_GAME_PROMPT: usize = 1;

const PROMPT_INSET: i32 = 0x20;

/// [D] C466: CONFIRM_BOX's size, centred on the page.
pub const STONE_BOX: (i32, i32, i32, i32) = (208, 176, CONFIRM_COLS, CONFIRM_ROWS);
/// [D] C466: thumb up, thumb down, as far apart as the save scroll's.
pub const STONE_WIDGETS: [Widget; 2] = [
    Widget::new(Rect::new(280, 240, 32, 32), CONFIRM_WIDGETS[0].kind),
    Widget::new(Rect::new(280 + CANCEL.0 - CONFIRM.0, 240, 32, 32), CONFIRM_WIDGETS[1].kind),
];

/// [D] C468: CONFIRM_WIDGETS 8 to the left, so the pair is centred in the box.
pub const MENU_WIDGETS: [Widget; 2] = [
    Widget::new(Rect::new(CONFIRM_YES.x - 8, CONFIRM_YES.y, 32, 32), CONFIRM_WIDGETS[0].kind),
    Widget::new(Rect::new(CONFIRM_NO.x - 8, CONFIRM_NO.y, 32, 32), CONFIRM_WIDGETS[1].kind),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// `Menu_Quit` → `FUN_0043441C`.
    Quit,
    /// [D] C466: Quit from a setup page; App_WndProc 0x004B29BE sets g_quitRequest = 1 unasked. [V]
    QuitSetup,
    /// [D] C468: Quit to the main menu with no save offered, as there is nothing to save or the world would not load
    /// (`link_check`); `exit_menu` is the box that offers one.
    ToMenu,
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
            Ask::Quit | Ask::QuitSetup | Ask::ToMenu => QUIT_PROMPT,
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
            Ask::Quit | Ask::QuitSetup => "Exit the game?",
            Ask::ToMenu => crate::screens::exit_menu::HEADING,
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
    /// B300: Escape over the box made it its own return screen, so No leads back to it.
    locked: bool,
}

impl ConfirmScreen {
    pub fn new(ask: Ask) -> ConfirmScreen {
        ConfirmScreen { ask, press: Press::default(), redraw: true, spoke: false, locked: false }
    }

    fn widgets(&self) -> &'static [Widget; 2] {
        match self.ask {
            Ask::QuitSetup => &STONE_WIDGETS,
            Ask::ToMenu => &MENU_WIDGETS,
            _ => &CONFIRM_WIDGETS,
        }
    }

    /// [D] C466: the load page's stone (`FUN_004148E4`) and hands (`Widget_Draw` `0x0040CFD2`, 004b0000.c:7067).
    fn draw_stone(&self, ctx: &Ctx, canvas: &mut Canvas) {
        let p = Pen { shadow: Some(font::SHADOW_GATEWAY), ..Pen::for_screen(ctx) };
        let (x, y, cols, rows) = STONE_BOX;
        p.window_from(canvas, WINDOW_SHEET, x, y, cols, rows);
        let s = ctx.assets.shell.text_or(GROUP_CONFIRM, self.ask.prompt(), self.ask.ours());
        p.body_centred(canvas, x, y + 34, cols * 16, &s, font::TEXT);
        draw_hands(ctx, canvas, true, &self.press, STONE_WIDGETS.map(|w| w.rect));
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
            // move selection opens; the siege lifts only with the march (C311).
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
            // [V] B300 watched: `FUN_0043441C` sets `g_screenId = g_screenIdSaved`, which a second Escape made `0x1E`.
            return if self.locked { Transition::Stay } else { Transition::Pop };
        }
        match self.ask {
            Ask::Quit | Ask::QuitSetup => Transition::Quit,
            Ask::ToMenu => crate::screens::exit_menu::to_menu(ctx),
            // FUN_0043BAF9 / FUN_0043BB68 / FUN_0043BDCD: `g_screenId = g_screenIdSaved;`, then on
            // yes `Battle_GiveUp` 0x0043BE65. [I] ours settles on the battlefield's next frame.
            // [V] Retreat/surrender's yes also writes `DAT_005653F4 = 1`/`2` (00430000.c:6783/6762):
            // xref touches finds it read only by NetCmd_Write_3E, as action 0x27's argument, which
            // NetAct_GiveUpDeferred 0x0044829F ignores; Battle_GiveUp does not read it. Not kept.
            // `DAT_00553ED8 = 1` on either answer is FUN_00423530's men-panel redraw count.
            Ask::Autocalc | Ask::Surrender | Ask::Retreat => {
                // `BattleOrder` writes an Autocalc's casualties back; `LiveBattle::act` cannot. C445.
                let op = if self.ask == Ask::Autocalc { BattleOp::Autocalc } else { BattleOp::Retreat };
                ctx.game.send(crate::command::BattleOrder { op });
                Transition::Pop
            }
            // [V] FUN_00433DEB 0x00433DEB `00430000.c:1225-1232`: `DAT_0057a0f0 != 0` is
            // `g_screenId = 0x2e; FUN_0042c64f();`. [I] ours settles on the battlefield's next frame. #225
            Ask::NewGame if ctx.game.battle.as_ref().is_some_and(|b| b.skirmish) => {
                if let Some(live) = ctx.game.battle.as_deref_mut() {
                    live.abandoned = true;
                }
                Transition::Pop
            }
            // Its `DAT_0057a0f0 == 0` arm (`00430000.c:1221`): `DAT_005C9274 = 1`; App_IdleFrame
            // (`00400000.c:8173-8176`) then runs `FUN_00497A34(0)`: `Music_Play("setup.wav", 0, 1)`
            // (`00490000.c:3286`), `g_setupPage = 1` (`:3304`), and `g_screenId = 0x1F` (`:3298`)
            // unless `FUN_004AF767("startXXX.pl8")` opens, then `0x3A` (`:3301`). [V] The GOG
            // install has no file of that name.
            Ask::NewGame => crate::screens::leave::to_front_end(ctx),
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

    /// C282: lords2-hd re-centres it. `[V]` all 13 `Ui_OpenConfirm` (`0x0040E6F2`) calls pass
    /// (0xA0, 0xA0): 004a0000.c:3853-3869, 00430000.c:1205, 1497, 4008, 4081, 6275, 6743, 6746, 6882.
    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Centred
    }

    fn darkens(&self) -> bool {
        self.ask == Ask::QuitSetup
    }

    // [V] Screen_HandleInput 0x004BA9C8 `004b0000.c:7311` runs Widget_Test over g_confirmWidgets; kind 5
    // plays Sound_RestartSlot(1) (`00400000.c:7627`), Press::press_delayed's click.
    fn take_clicks(&mut self) -> u8 {
        self.press.take_clicks()
    }

    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        // [D] ours, C313, B300, fixed: Ui_ConfirmClicked 0x00434E1F is reached by the two widgets only
        // (`00430000.c:2276-2280`); ours takes Escape as the thumb down.
        // [V] B300, not fixed: `Menu_Quit` 0x004343F8 runs again over the box: `Ui_OpenConfirm` 0x0040E6F2 saves
        // `g_screenId` (`0x1E`), and writes the exit prompt and callback over this box's own.
        if event == Event::KeyDown(crate::input::Key::Escape) {
            // C466, C468: B300 is `Menu_Quit`'s, which neither of these is.
            let fixed = ctx.game.presentation_quirks.escape_closes_what_is_open || matches!(self.ask, Ask::QuitSetup | Ask::ToMenu);
            if fixed && self.press.busy() {
                return Transition::Stay;
            }
            self.redraw = true;
            if fixed {
                return self.answer(ctx, false);
            }
            // [V] `FUN_0043441C` leaves for setup or quits on Yes only. [D] ours, C257, C316, #355: the leave box, or C468's,
            // goes over the question, where the original's exit box replaces it, so No comes back to it.
            let out = crate::screens::exit_menu::ask(ctx.game);
            if out != ScreenId::Confirm(Ask::Quit) && self.ask != Ask::Quit {
                return Transition::Push(out);
            }
            self.ask = Ask::Quit;
            self.locked = true;
            self.spoke = false;
            return Transition::Stay;
        }
        let fired = self.press.event(self.widgets(), event);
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
            speak(ctx.game, self.ask.prompt());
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
        if self.ask == Ask::QuitSetup {
            return self.draw_stone(ctx, canvas);
        }
        let p = Pen::for_screen(ctx);
        p.window(canvas, CONFIRM_BOX.x, CONFIRM_BOX.y, CONFIRM_COLS, CONFIRM_ROWS, crate::shell::BOX_SET);
        // Rule 6: the player's own `L2.eng` group 10 says the words.
        // Screen_ConfirmBox 0x0040CCFA: `Eng_DrawString(10, g_confirmPrompt, …)` draws the group's bytes as
        // they are; the `to_uppercase` that stood here widened *"Exit the
        // game?"* past the box's own right edge at `0x90 + 14 * 16`.
        if self.ask == Ask::ToMenu {
            p.body_centred(canvas, CONFIRM_BOX.x, CONFIRM_BOX.y + PROMPT_INSET, CONFIRM_BOX.w, self.ask.ours(), font::TEXT);
        } else {
            let s = ctx.assets.shell.text_or(GROUP_CONFIRM, self.ask.prompt(), self.ask.ours());
            p.body(canvas, CONFIRM_BOX.x + PROMPT_INSET, CONFIRM_BOX.y + PROMPT_INSET, &s, font::TEXT);
        }
        // `g_confirmWidgets` (`0x004DD310`): frames 29 and 31.
        draw_hands(ctx, canvas, false, &self.press, self.widgets().map(|w| w.rect));
    }
}

pub(crate) fn speak(game: &mut crate::Game, prompt: usize) {
    if let Some(&line) = crate::audio::names::speech::CONFIRM_PROMPT.get(prompt) {
        game.spoken = (game.spoken.0.wrapping_add(1), line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::battlefield::BattlefieldScreen;
    use l2_sim::{runner::Army, Troop};

    /// FUN_0043BAF9, FUN_0043BB68, FUN_0043BDCD. Ablation: either `BattleOp` in `answer`.
    #[test]
    fn each_battle_question_queues_its_own_order() {
        let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
        let army = |owner| Army { troops: &[(Troop::Peasants, 8u16)], owner, human: true };
        let runner = l2_sim::runner::BattleRunner::deploy_armies(field, 1, army(2), army(1));
        let mut b = crate::battlefield::LiveBattle::new(runner, 0, 0, 0, None, 1, 1);
        b.skirmish = true;
        let mut game = crate::Game::new(1);
        game.battle = Some(Box::new(b));
        game.net.lockstep = true;
        let assets = crate::game::Assets::placeholder();
        for ask in [Ask::Autocalc, Ask::Surrender, Ask::Retreat] {
            ConfirmScreen::new(ask).answer(&mut Ctx { game: &mut game, assets: &assets }, true);
        }
        let sent = [BattleOp::Autocalc, BattleOp::Retreat, BattleOp::Retreat];
        assert_eq!(game.net.outbox, sent.map(|op| crate::command::BattleOrder { op }.into()));
    }

    /// #225, FUN_00433DEB 0x00433DEB. Ablation: the `Ask::NewGame if … skirmish` arm in `answer`
    /// (title page), and `if !live.abandoned` in `BattlefieldScreen::settle` (survivors written).
    #[test]
    fn new_game_in_a_skirmish_goes_to_the_ratings_sheet_with_no_losses_written() {
        assert_eq!(abandon(false), crate::screens::ratings::Ending::Fought);
    }

    /// B359. Ablation: `last.ending =` in `BattlefieldScreen::settle`.
    #[test]
    fn with_b359_fixed_new_game_in_a_skirmish_is_a_withdrawal() {
        assert_eq!(abandon(true), crate::screens::ratings::Ending::Withdrew { local: true });
    }

    fn abandon(fixed: bool) -> crate::screens::ratings::Ending {
        let dir = std::env::temp_dir().join(format!("l2-newgame-225-{fixed}-{}", std::process::id()));
        let _saves = crate::saves::scoped_dir(&dir);
        let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
        let runner = l2_sim::runner::BattleRunner::deploy_armies(
            field,
            0x5EED,
            Army { troops: &[(Troop::Peasants, 12u16)], owner: 2, human: true },
            Army { troops: &[(Troop::Peasants, 8u16)], owner: 1, human: true },
        );
        let mut b = crate::battlefield::LiveBattle::new(runner, 0, 0, 0, None, 1, 1);
        b.skirmish = true;
        let mut game = crate::Game::new(1);
        game.presentation_quirks.leaving_a_skirmish_is_a_withdrawal = fixed;
        game.battle = Some(Box::new(b));
        let mustered = crate::screens::ratings::Snapshot::of([20, 0, 0, 0, 0, 0, 0]);
        game.battle_master.begin((1, 2), l2_sim::SIDE_B, mustered, mustered);
        let assets = crate::game::Assets::placeholder();
        let mut ctx = Ctx { game: &mut game, assets: &assets };

        let t = ConfirmScreen::new(Ask::NewGame).answer(&mut ctx, true);
        assert_eq!(t, Transition::Pop, "back to the battlefield, which settles");
        let t = BattlefieldScreen::new().update(&mut ctx);
        assert_eq!(t, Transition::Replace(ScreenId::Ratings), "g_screenId = 0x2e, 00430000.c:1227");
        assert!(game.battle.is_none());
        let last = game.battle_master.last;
        assert_eq!((last.mine.1.men, last.theirs.1.men), (20, 20), "no Battle_WriteBackCasualties");
        let _ = std::fs::remove_dir_all(&dir);
        last.ending
    }

    #[test]
    fn new_game_outside_a_skirmish_still_goes_to_the_title_page() {
        let mut game = crate::Game::new(1);
        let assets = crate::game::Assets::placeholder();
        let t = ConfirmScreen::new(Ask::NewGame).answer(&mut Ctx { game: &mut game, assets: &assets }, true);
        assert_eq!(t, Transition::Goto(ScreenId::Setup(crate::screens::setup::SetupPage::Title)));
    }
}
