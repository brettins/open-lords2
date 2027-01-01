use super::*;
use crate::original_saves;
use crate::screens::saveload::list::{Answer, Place, SaveList};
use crate::input::{Event, Rect};
use crate::press::Press;
use crate::saves::{self, Entry};
use l2_net::Quirk;
use crate::screen::{Ctx, Landing, Transition};

impl SaveLoadScreen {
    pub fn new(mode: Mode) -> SaveLoadScreen {
        let entries = saves::list();
        let mut screen = SaveLoadScreen {
            mode,
            entries,
            gathered: false,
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
            list: None,
            picked: None,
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

    /// C416: a game to load can be the original's; the lobby's picker sends our own bytes to the room.
    fn gather(&mut self, ctx: &Ctx) {
        if std::mem::replace(&mut self.gathered, true) || self.mode == Mode::Save || self.resume {
            return;
        }
        let Some(originals) = &ctx.assets.originals else { return };
        self.entries.extend(originals.list());
        self.entries.sort_by(|a, b| a.name.cmp(&b.name));
        self.select(0);
    }

    /// C410: the list this box is drawn as, or `None` for `Screen_SaveLoad`'s own.
    pub fn list(&mut self, ctx: &Ctx) -> Option<&mut SaveList> {
        self.gather(ctx);
        if ctx.game.prefs.save_list && self.list.is_none() {
            let place = match (self.is_front_end(), self.resume) {
                (true, _) => Place::Menu,
                (_, true) => Place::Lobby,
                _ => Place::Game,
            };
            self.list = Some(SaveList::open(self.mode, place, &self.entries, ctx));
        }
        self.list.as_mut().filter(|_| ctx.game.prefs.save_list)
    }

    /// C410: the list picked a name, and [`Self::begin`] and [`Self::confirm`] do the rest as for the original's box.
    pub(super) fn answered(&mut self, answer: Answer, ctx: &mut Ctx) -> Transition {
        match answer {
            Answer::Stay => {}
            Answer::Close => return Transition::Pop,
            Answer::Failed(why) => self.status = Status::Failed(why),
            Answer::Load(entry) => {
                self.name = begin_name(&entry.name);
                self.picked = Some(entry.path);
                self.begin(ctx);
            }
            Answer::Save(name) => {
                self.name = begin_name(&name);
                self.begin(ctx);
            }
        }
        Transition::Stay
    }

    pub fn is_front_end(&self) -> bool {
        self.shift != (0, 0)
    }

    /// `Ui_DrawText` 0x00402637: `cmp eax,0x1f` at 0x402655 on `g_screenId` swaps the pair
    /// 0x10 / 0x1F for 0x36 / 0x2C; page 3 is screen 0x1F, in-game is 0x35 / 0x36. [V] #186
    pub fn shadow(&self) -> (u8, u8) {
        if self.is_front_end() { Place::Menu.shadow() } else { Place::Game.shadow() }
    }

    pub fn row(&self, i: usize) -> Rect {
        let r = Self::row_rect(i);
        Rect::new(r.x + self.shift.0, r.y + self.shift.1, r.w, r.h)
    }

    pub(crate) fn let_go(&mut self) {
        self.press.release();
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
        if self.mode == Mode::Load && self.picked.is_none() && self.entry_named(&name).is_none() {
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

    /// `FUN_004976A1` (`0x004976A1`), which `Save_Read` calls last (`004a0000.c:5954`): `g_screenId = 0`
    /// (`00490000.c:3128`), then `if (g_battlePhase == 2) FUN_00477C89()` (`0x004977CF`), which sets `0x29`
    /// (`00470000.c:3240`). `g_battlePhase` (`0x0057C8FC`) is only ever 0 or 2. Setup page 3 lands the same way:
    /// Setup_StartGame `0x00432A82` skips `g_screenId = 0` when DAT_005AEB8C, "a game was loaded", is set. [V]
    fn landing(ctx: &Ctx) -> Transition {
        Transition::Resume(match ctx.game.battle.as_deref() {
            None => Landing::Map,
            // DAT_0057A0F0: Battle_CheckOutcome `0x00477DFC`.
            Some(b) if b.skirmish => Landing::Skirmish,
            Some(_) => Landing::Battle,
        })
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
                let Some(path) = self.path_of(&name) else {
                    return Transition::Pop;
                };
                // FUN_004AD9F0 :5712 `g_screenId == 0x1F`: Save_Read, then Setup_StartGame.
                // [D] :5717-5736 starts the game whatever Save_Read returned; starting over a
                // half-read world is not safe, so a failed read keeps the box up with 40/4.
                let front = self.is_front_end();
                match saves::open(&path, ctx.game, ctx.assets) {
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
                        // [D] g_battleCounty 0x0056822C is save block 54 [V], and an original save brings it; ours holds
                        // none, so the last game's stays.
                        if !original_saves::is_original(&path) {
                            game.kingdom.campaign.battle_county = ctx.game.kingdom.campaign.battle_county;
                        }
                        // [D] C427: B108's switch is the player's own, not the save's.
                        let kept = prefs.fixes.reproduces(Quirk::LoadKeepsLastMoveCosts);
                        // g_moveCost 0x004F4080 is .bss and in no Save_Write block: a load keeps the last game's [V].
                        let last = &ctx.game.kingdom.campaign.move_cost;
                        // `Move_BuildCostMap` (`0x0046FF43`).
                        let rebuilt = || game.kingdom.campaign.map.cost_map();
                        game.kingdom.campaign.move_cost = if kept { last.clone() } else { rebuilt() };
                        let worlds = ctx.game.next_world();
                        *ctx.game = game;
                        ctx.game.worlds = worlds;
                        ctx.game.tips = tips;
                        ctx.game.chosen_gold = chosen;
                        ctx.game.music_cues = cues;
                        ctx.game.keep_prefs(prefs);
                        crate::save::take_the_players_fixes(ctx.game);
                        // C468: the fixes go in by an order, which is none of the player's.
                        ctx.game.unsaved = false;
                        Self::landing(ctx)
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
                if ctx.game.net.is_joiner() {
                    self.status = Status::NetworkGame;
                    return Transition::Stay;
                }
                let name = self.name.text().trim().to_string();
                // SaveLoad_Tick 0x004AD9F0 :5756-5760: `g_screenId = g_screenIdSaved;
                // DAT_00591548 = Save_Write(..)`; Menu_SaveGame 0x00433F49 clears that latch
                // before anything reads it, so a failed write closes the box and says nothing. [V]
                // [D] Save_Write takes any name; ours refuses one that is not a safe file name.
                if saves::is_valid_name(&name) {
                    let wrote = saves::write(&name, ctx.game);
                    // [D] C410: the list says so, with 40/4, and stays up.
                    if let (Err(e), true) = (&wrote, self.list.is_some()) {
                        self.status = Status::Failed(e.to_string());
                        return Transition::Stay;
                    }
                    if wrote.is_ok() {
                        ctx.game.unsaved = false;
                    }
                }
                Transition::Pop
            }
        }
    }

    fn path_of(&mut self, name: &str) -> Option<std::path::PathBuf> {
        self.picked.take().or_else(|| self.entry_named(name).map(|e| e.path.clone()))
    }

    /// C416: the clicked row while its name stands, since one of ours can be named `x.sav`; else the name typed.
    /// `Path_AddExtension` (`SaveLoad_Tick` `0x004AD9F0`) gives a bare name the original's `.sav`.
    fn entry_named(&self, name: &str) -> Option<&Entry> {
        let find = |ok: &dyn Fn(&&Entry) -> bool| self.entries.iter().find(ok);
        let row = self.selected.and_then(|i| self.entries.get(i)).filter(|e| e.name == name);
        let bare = format!("{name}.sav");
        row.or_else(|| find(&|e| e.name == name)).or_else(|| find(&|e| e.original && e.name == bare))
    }

    /// C263: the lobby's picker. The typed name's save goes to the room, not into this
    /// world; a failed read keeps the box up with its line, as the front end's does.
    fn pick_resume(&mut self, ctx: &mut Ctx) -> Transition {
        let name = self.name.text().trim().to_string();
        let Some(path) = self.path_of(&name) else {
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

