#![allow(unused_imports)]
use super::*;
use super::screen_impl::*;
use super::*;
use super::helpers::*;
use super::tests::*;
use l2_view::{text, Canvas};
use crate::input::{Event, Key, Rect};
use crate::press::{Press, Widget};
use crate::saves::{self, Entry};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::shell::{self, font, Pen};

impl SaveLoadScreen {
    pub fn new(mode: Mode) -> SaveLoadScreen {
        let entries = saves::list();
        let mut screen = SaveLoadScreen {
            mode,
            entries,
            top: 0,
            selected: None,
            name: begin_name(""),
            status: Status::Idle,
            press: Press::new(),
            working: 0,
            latched: false,
            redraw: false,
            shift: (0, 0),
            resume: false,
        };
        if mode == Mode::Load {
            screen.select(0);
        }
        screen
    }

    /// Setup page 3: FUN_004335F0 hotspot 4 / FUN_00432CC8 hotspot 2 open it with
    /// `Edit_Begin(&DAT_004EA130, 8, 0xA0, 1)` and the box at [`FRONT_END`]. [V]
    pub fn front_end() -> SaveLoadScreen {
        let mut s = SaveLoadScreen::new(Mode::Load);
        s.shift = (FRONT_END.0 - BOX_X, FRONT_END.1 - BOX_Y);
        s
    }

    /// C263: the lobby's picker; [`Self::confirm`] hands the save to the room.
    pub fn for_resume() -> SaveLoadScreen {
        let mut s = SaveLoadScreen::new(Mode::Load);
        s.resume = true;
        s
    }

    #[cfg(test)]
    pub(crate) fn set_entries(&mut self, entries: Vec<Entry>) {
        self.entries = entries;
    }

    #[cfg(test)]
    pub(crate) fn set_name(&mut self, name: &str) {
        self.name = begin_name(name);
    }

    pub fn is_front_end(&self) -> bool {
        self.shift != (0, 0)
    }

    /// `Ui_DrawText` 0x00402637: `cmp eax,0x1f` at 0x402655 on `g_screenId` swaps the pair
    /// 0x10 / 0x1F for 0x36 / 0x2C; page 3 is screen 0x1F, in-game is 0x35 / 0x36. [V] #186
    pub fn shadow(&self) -> (u8, u8) {
        if self.is_front_end() { font::SHADOW_GATEWAY } else { font::SHADOW }
    }

    pub fn row(&self, i: usize) -> Rect {
        let r = Self::row_rect(i);
        Rect::new(r.x + self.shift.0, r.y + self.shift.1, r.w, r.h)
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    pub fn name(&self) -> String {
        self.name.text()
    }

    pub fn name_field(&self) -> &crate::text::TextField {
        &self.name
    }

    pub fn row_rect(i: usize) -> Rect {
        let (col, row) = (i % COLS, i / COLS);
        let x = LIST.0 + col as i32 * COL_W;
        let right = (INTERIOR.0 + INTERIOR.2).min(x + COL_W - 8);
        Rect::new(x, LIST.1 + row as i32 * ROW_H, right - x, ROW_H)
    }

    pub(crate) fn max_top(&self) -> usize {
        let over = self.entries.len().saturating_sub(PAGE);
        over.div_ceil(SCROLL_STEP) * SCROLL_STEP
    }

    pub(crate) fn scroll(&mut self, by: i32) {
        let max = self.max_top() as i32;
        self.top = (self.top as i32 + by).clamp(0, max) as usize;
    }

    pub(crate) fn at(&self, x: i32, y: i32) -> Option<usize> {
        (0..PAGE)
            .find(|&i| self.row(i).contains(x, y))
            .map(|i| self.top + i)
            .filter(|&i| i < self.entries.len())
    }

    pub(super) fn select(&mut self, i: usize) {
        let Some(entry) = self.entries.get(i) else { return };
        self.selected = Some(i);
        self.name = begin_name(&entry.name);
    }

    /// **`DAT_005CD41C = 100`**, which is the whole of the thumb up's handler
    /// and of Enter's: arm the latch, and let [`WORK_FRAMES`] run — which at
    /// the original's unthrottled loop rate is 1.3 ms, so [`WORK_TICKS`] of
    /// ours.
    ///
    /// the handler's: the tick that takes the latch up plays `S040_02.wav` on
    /// `g_screenId == '6'` — the save box — and `S040_01.wav` on anything else,
    /// which here is the load box. `[V]`, two `if`s and not an `if`/`else`.
    ///
    // sfx: FUN_004ad9f0#1,FUN_004ad9f0#2
    pub(super) fn begin(&mut self, ctx: &mut Ctx) {
        self.working = WORK_TICKS;
        self.status = Status::Working;
        // SaveLoad_Tick 0x004AD9F0 :5791-5794: `if (!FUN_004af767(path)) { DAT_00591548 = 1;
        // DAT_0057d3c4 = 400; }` on the load box, before the sound. [V]
        let name = self.name.text().trim().to_string();
        if self.mode == Mode::Load && !self.entries.iter().any(|e| e.name == name) {
            self.latched = true;
            self.working = FAIL_TICKS;
            self.status = Status::Failed(format!("{name:?} IS NOT A SAVED GAME"));
        }
        let line = match self.mode {
            Mode::Save => crate::audio::names::speech::SAVE_GAME,
            Mode::Load => crate::audio::names::speech::LOAD_GAME,
        };
        ctx.game.spoken = (ctx.game.spoken.0.wrapping_add(1), line);
    }

    pub fn working(&self) -> u8 {
        self.working
    }

    pub(crate) fn fire(&mut self, ctx: &mut Ctx, widget: usize) -> Transition {
        match widget {
            // `FUN_004342F3`.
            0 => {
                self.begin(ctx);
                Transition::Stay
            }
            // `SaveLoad_Cancel` (`0x00434308`): `g_screenId = g_screenIdSaved`.
            1 => Transition::Pop,
            2 => {
                self.scroll(-(SCROLL_STEP as i32));
                Transition::Stay
            }
            _ => {
                self.scroll(SCROLL_STEP as i32);
                Transition::Stay
            }
        }
    }

    /// Where a load lands, **read from the loader** and no longer inferred from
    /// the block table: `FUN_004976A1` (`0x004976A1`), which `Save_Read` calls
    /// last (`004a0000.c:5956`), sets `g_screenId = 0` (`00490000.c:3098`) and
    /// then `if (g_battlePhase == 2) FUN_00477C89()`, whose only caller that is
    /// and which sets `g_screenId = 0x29` (`00470000.c:3194`). `g_battlePhase`
    /// (`0x0057C8FC`) is block **14** and is only ever 0 or 2 — seventeen
    /// writes, `grep "g_battlePhase = "` — while `g_screenId` (`0x004EAC50`) is
    /// in no block. `[V]`
    fn landing(&self, ctx: &Ctx) -> Transition {
        if ctx.game.battle.is_some() {
            Transition::Resume(ScreenId::Battlefield)
        } else {
            // A battlefield left standing over a save with no battle pops
            // itself: `BattlefieldScreen::handle`'s first statement is
            // `if ctx.game.battle.is_none() { return Transition::Pop }`.
            Transition::Pop
        }
    }

    /// The load or the save itself — what `SaveLoad_Tick` does when
    /// `DAT_0057D3C4` reaches zero. Everything that can go wrong comes back as
    /// a [`Status`] and the screen stays open; only success closes it.
    pub(crate) fn confirm(&mut self, ctx: &mut Ctx) -> Transition {
        match self.mode {
            Mode::Load if self.resume => self.pick_resume(ctx),
            Mode::Load => {
                // [D] C245: the swap below would change one peer's world only.
                if ctx.game.net.lockstep {
                    self.status = Status::NetworkGame;
                    return Transition::Stay;
                }
                // **The path comes from the edit buffer, not from the
                // highlighted row.** `SaveLoad_Tick` (`0x004AD9F0`) is
                // `Str_Copy(0x4EA130, 0x4EAD60, 0xC); Path_AddExtension(…)` —
                // twelve bytes of the *typed* name — and clicking a row is what
                // puts a name into the buffer. So one road, and the mouse joins
                // it upstream. Ours read `selected` and ignored what was typed.
                let name = self.name.text().trim().to_string();
                // SaveLoad_Tick 0x004AD9F0 :5746: `g_screenId = g_screenIdSaved` precedes
                // `Save_Read`, so a load that fails closes the box silently. [V]
                let Some(i) = self.entries.iter().position(|e| e.name == name) else {
                    return Transition::Pop;
                };
                // FUN_004AD9F0 :5712 `g_screenId == 0x1F`: Save_Read, then Setup_StartGame.
                // [D] :5717-5736 starts the game whatever Save_Read returned; starting over a
                // half-read world is not safe, so a failed read keeps the box up with 40/4.
                let front = self.is_front_end();
                let tables = ctx.game.kingdom.tables;
                match saves::read_path_with(&self.entries[i].path, tables, ctx.assets.custom_maps()) {
                    Ok(mut game) => {
                        let tips = ctx.game.tips;
                        // A preference is the machine's, never the world's
                        // (`crate::game::Prefs`); `Save_Read` `0x004ADFE6` reads its
                        // blocks over the world, and `g_optTipScreens`' only writers are
                        // `Options_SetDefaults` (004a0000.c:6090) and `Opt_ToggleTipScreens`
                        // `0x00434787` (00430000.c:1716), neither in a load.
                        let prefs = ctx.game.prefs;
                        // FUN_0049C995 0x0049C995 :5760. [I] whether g_saveBlocks holds 0x0053F278.
                        let chosen = ctx.game.chosen_gold;
                        // FUN_004976A1 `00490000.c:3149`: a load re-picks the campaign bed. [V]
                        let cues = ctx.game.music_cues.wrapping_add(1);
                        // g_battleCounty is .bss and Save_Read 0x004ADFE6 does not read it [I].
                        game.kingdom.campaign.battle_county = ctx.game.kingdom.campaign.battle_county;
                        // g_moveCost 0x004F4080 is .bss and in no Save_Write block: a load keeps the last game's [V].
                        game.kingdom.campaign.move_cost = ctx.game.kingdom.campaign.move_cost.clone();
                        let worlds = ctx.game.next_world();
                        *ctx.game = game;
                        ctx.game.worlds = worlds;
                        ctx.game.tips = tips;
                        ctx.game.chosen_gold = chosen;
                        ctx.game.music_cues = cues;
                        ctx.game.keep_prefs(prefs);
                        // FUN_004976A1 `0x004977CF`: `g_battlePhase == 2` lands on 0x29 from setup page 3 too; Setup_StartGame
                        // `0x00432A82` skips `g_screenId = 0` when DAT_005AEB8C, "a game was loaded", is set. [V]
                        if front {
                            match ctx.game.battle.as_deref() {
                                None => return Transition::Push(ScreenId::Campaign),
                                // DAT_0057A0F0 (skirmish, save block 201): Battle_CheckOutcome `0x00477DFC` ends a skirmish
                                // on 0x2E with g_appPhase 2, the front end, so no map goes under it. [V]
                                Some(b) if b.skirmish => return Transition::Push(ScreenId::Battlefield),
                                Some(_) => {}
                            }
                        }
                        self.landing(ctx)
                    }
                    // [D] C239: a version mismatch keeps the in-game box up too.
                    Err(e) => match load_failure(&e, front) {
                        Some(status) => {
                            self.latched = true;
                            self.working = FAIL_TICKS;
                            self.status = status;
                            Transition::Stay
                        }
                        None => Transition::Pop,
                    },
                }
            }
            Mode::Save => {
                // `Menu_SaveGame` (`0x00433F49`) is reachable from the
                // battlefield — `Screen_FrameInput`'s `0x29` arm opens with
                // `Menu_OpenDropdown` and neither the opener nor the handler
                // tests `g_battlePhase` — and the original's `.sav` is a memory
                // dump, so the battle goes into it. `crate::save::battle` now
                // writes it, and the refusal that stood here is gone.
                // [D] C257: the host's save is the game's; a joiner keeps no copy.
                if ctx.game.net.lockstep && !ctx.game.net.hosting {
                    self.status = Status::NetworkGame;
                    return Transition::Stay;
                }
                let name = self.name.text().trim().to_string();
                // SaveLoad_Tick 0x004AD9F0 :5756-5760: `g_screenId = g_screenIdSaved;
                // DAT_00591548 = Save_Write(..)`; Menu_SaveGame 0x00433F49 clears that latch
                // before anything reads it, so a failed write closes the box and says nothing. [V]
                // [D] Save_Write takes any name; ours refuses one that is not a safe file name.
                if saves::is_valid_name(&name) {
                    let _ = saves::write(&name, ctx.game);
                }
                Transition::Pop
            }
        }
    }

    /// C263: the lobby's picker. The typed name's save goes to the room, not into this
    /// world; a failed read keeps the box up with its line, as the front end's does.
    fn pick_resume(&mut self, ctx: &mut Ctx) -> Transition {
        let name = self.name.text().trim().to_string();
        let Some(path) = self.entries.iter().find(|e| e.name == name).map(|e| e.path.clone()) else {
            return Transition::Pop;
        };
        let read = saves::read_path_with(&path, ctx.game.kingdom.tables, ctx.assets.custom_maps());
        match (read, std::fs::read(&path)) {
            (Ok(game), Ok(bytes)) => {
                let mut resume = crate::net::Resume::of(&game, bytes);
                resume.map_file = ctx.assets.custom_map(game.map_slot).map(|c| c.bytes.clone());
                ctx.game.net.resume = Some(Box::new(resume));
                Transition::Pop
            }
            (Err(e), _) => {
                self.latched = true;
                self.working = FAIL_TICKS;
                self.status = load_failure(&e, true).unwrap_or(Status::Idle);
                Transition::Stay
            }
            (Ok(_), Err(_)) => Transition::Pop,
        }
    }

    pub(super) fn edit(&mut self, event: Event, ctx: &Ctx) -> bool {
        // arm: 0x004BA9C8/saveload-name key
        let m = crate::text::FontMetrics::of(&ctx.assets.shell);
        if !self.name.event(event, &m) {
            return false;
        }
        self.status = Status::Idle;
        true
    }
}

