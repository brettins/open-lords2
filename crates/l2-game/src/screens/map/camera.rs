use super::*;

impl MapScreen {
    pub fn county_at(&self, x: i32, y: i32) -> u8 {
        if !self.on_map(x, y) {
            return 0;
        }
        let (x, y) = self.in_plane(x, y);
        self.tags.at(x, y)
    }

    pub(super) fn toggle_zoom(&mut self, ctx: &mut Ctx) {
        if self.zoom.id == NEAR.id {
            self.show_far_at(0x0C, 0x0E);
            self.set_zoom(ctx, FAR);
            self.status = "ZOOMED OUT".into();
        } else {
            self.set_zoom(ctx, NEAR);
            self.view = self.saved.clamped(&self.zoom);
            self.status = "ZOOMED IN".into();
        }
    }

    /// `Map_ZoomOut` (`0x00434FD5`) 00430000.c:2453: (0x0C, 0x0E); C282 shifts it by the added columns.
    pub(super) fn show_far_at(&mut self, row: i32, col: i32) {
        self.keep_county = false;
        self.saved = self.view;
        self.orig_row = self.original_view().row;
        self.zoom_to(FAR);
        let shift = self.zoom.shift(&FAR);
        self.view = Viewport::new(row, col - shift).clamped(&self.zoom);
    }

    pub(super) fn zoom_to(&mut self, zoom: Zoom) {
        let extra = Frame::wide_origin(self.frame_w);
        let was = self.zoom.ratio;
        self.zoom = if zoom.id == NEAR.id { NEAR.around(extra, self.ratio, self.around) } else { zoom.around(extra, Ratio::ONE, self.around) };
        if self.zoom.ratio != was {
            self.lay_planes();
        }
    }

    /// `g_mapZoom` is a global in the original and is read from three arms that
    /// are not on this screen: `Map_EdgeScroll`'s far-zoom refusal, which is
    /// what decides whether the information panel closes on an edge hover, and
    /// the `if (g_mapZoom != 2)` at the head of `FUN_00438ACC` and
    /// `FUN_0043893C`. Our overlays cannot reach this screen, so the value has
    /// to be somewhere they can see, and a projection written at the one write
    /// site cannot drift from the thing it projects.
    pub(super) fn set_zoom(&mut self, ctx: &mut Ctx, zoom: Zoom) {
        self.zoom_to(zoom);
        ctx.game.map_zoom_far = zoom.id == FAR.id;
    }

    pub(crate) fn scroll(&mut self, dir: Dir) -> bool {
        // C314 [D]: the original's column takes the step, held to 0..=56 as Map_ClampScroll
        // 0x00429B1D holds it [V], also where the widened view is at the map's edge and stays.
        if self.zoom.id == NEAR.id {
            let step = Zoom { scroll_step: self.zoom.scroll_step, ..NEAR };
            if let Some(v) = self.original_view().scrolled(dir, &step) {
                (self.orig_row, self.orig_col, self.keep_county) = (v.row, v.col, false);
            }
        }
        match self.view.scrolled(dir, &self.zoom) {
            Some(v) => {
                self.view = v;
                self.opened = true;
                true
            }
            None => false,
        }
    }

    /// `Map_CentreOnTile`. Reached from a minimap click, from a click on a
    /// county town, and from `Field_SetType`'s caller — the original centres
    /// the map before it opens anything over it (`docs/decisions.md` C22).
    pub fn centre_on_tile(&mut self, x: usize, y: usize) {
        self.view = Viewport::centred_on_tile(x, y, &self.zoom);
        // C314: Map_CentreOnTile 0x0043278B 00430000.c:365 moves the view at zoom 0 only [V].
        if self.zoom.id == NEAR.id {
            let v = Viewport::centred_on_tile(x, y, &NEAR);
            (self.orig_row, self.orig_col, self.keep_county) = (v.row, v.col, false);
        }
        self.opened = true;
    }

    /// `Minimap_Click` (`0x0043253A`)'s select and recentre.
    pub(super) fn go_to_county(&mut self, ctx: &mut Ctx, county: u8) {
        if county == 0 || !ctx.game.select(county) {
            return;
        }
        let id = usize::from(county);
        self.centre_on_tile(ctx.game.anchor_x[id].into(), ctx.game.anchor_y[id].into());
        self.status = format!("COUNTY {county} SELECTED");
    }

    /// `FUN_00476768` is the original's shape for the ending: dismissing the
    /// message that set `DAT_0053F0C4` calls `FUN_00497879` — which advances the
/// campaign counter on a win — and sets `g_screenId = 0x1C`.
    pub(crate) fn end_turn(&mut self, ctx: &mut Ctx) -> Transition {
        // Turn_End 0x0043AC23: `if (g_messageGroup != 0) Msg_Dismiss();` ahead of its 999 test [V].
        // [D] C346: a letter that ended the game leaves for 0x1C. With `aiStep != 999` `Turn_End` goes
        // on to `FUN_0043AD25` (`0x0043AD25`), whose `g_screenId = 0` puts the map back [V].
        if ctx.game.messages.is_open() {
            if let Some(end) = crate::message::dismiss(ctx.game).end_screen() {
                return end;
            }
        }
        if turn::turn_opening(ctx.game) && !ctx.game.net.lockstep {
            ctx.game.turn_clock.defer_end_turn();
            return Transition::Stay;
        }
        if turn::turn_in_flight(ctx.game) || self.fading.is_some() || turn::fade_due(ctx.game) {
            return Transition::Stay;
        }
        self.gold_at_turn_start = ctx.game.gold();
        self.slider_held = false;
        // `Turn_End` (`0x0043AC23`): 999 into the person's own `aiStep`, which
        // is the last thing phase 4's wait needs once the AI realms have taken
        // their steps on the frames before this one.
        let step = ctx.issue(crate::command::EndTurn {});
        self.status = "ENDING THE TURN...".into();
        self.scrolled = true;
        let before = self.gold_at_turn_start;
        self.settle_turn(ctx, step, before)
    }

    pub(super) fn wind(&mut self, ctx: &mut Ctx) -> Transition {
        // #493: a season `net::frame` or a battle's order finished; its fade is `Turn_Tick`'s, 0x0049A010.
        if let Some(done) = ctx.game.net.done.take() {
            let before = self.gold_at_turn_start;
            return self.finish_turn(ctx, *done, before);
        }
        // C431: a unit is drawn at its place inside the tile, so each part-tile `Unit_Step` (`0x00465D28`) takes is a new picture.
        let units = ctx.game.kingdom.campaign.units.iter();
        let walkers: Vec<_> = units.filter(|(_, u)| u.moving).map(|(_, u)| (u.x, u.y, u.sub_tile)).collect();
        if walkers != self.walkers {
            self.walkers = walkers;
            self.scrolled = true;
        }
        // [D] C431: the report waits for an open letter; `Msg_Pump` (`0x00472E46`) dismisses the letter under screen `0x13` [V].
        let g = &*ctx.game;
        if !g.net.reports.is_empty() && !g.messages.is_open() && turn::pending_question(g).is_none() {
            return Transition::Push(ScreenId::BattleResult);
        }
        if ctx.game.net.lockstep {
            crate::screens::battle::time_the_answer(ctx);
        }
        // A network game's world winds in `net::frame`; the screen only watches.
        let wound = if ctx.game.net.lockstep { turn::observe(ctx.game) } else { turn::wind(ctx.game) };
        match wound {
            turn::Wound::EndTurnDue => self.end_turn(ctx),
            turn::Wound::Asking => Transition::Push(ScreenId::BattlePrompt),
            turn::Wound::Reporting => Transition::Push(ScreenId::BattleResult),
            turn::Wound::Stepped(step) => {
                self.scrolled = true;
                let before = self.gold_at_turn_start;
                self.settle_turn(ctx, step, before)
            }
            turn::Wound::Idle { stepped } => {
                self.scrolled |= stepped > 0;
                Transition::Stay
            }
        }
    }

    pub(super) fn settle_turn(&mut self, ctx: &mut Ctx, step: turn::TurnStep, before: i32) -> Transition {
        match step {
            turn::TurnStep::Ask(_) => return Transition::Push(ScreenId::BattlePrompt),
            turn::TurnStep::Report(_) => return Transition::Push(ScreenId::BattleResult),
            turn::TurnStep::Running => return Transition::Stay,
            turn::TurnStep::Stuck => {
                self.status = "THE TURN MACHINE DID NOT COME ROUND".into();
                return Transition::Stay;
            }
            turn::TurnStep::Done(outcome) => self.finish_turn(ctx, *outcome, before),
        }
    }

    pub(super) fn finish_turn(
        &mut self,
        ctx: &mut Ctx,
        outcome: turn::TurnOutcome,
        before: i32,
    ) -> Transition {
        let change = ctx.game.gold() - before;
        let fought = outcome.battles.len();
        let status = format!(
            "{} {} {} - {} MSG{}",
            season_name(ctx.game.kingdom.season),
            ctx.game.kingdom.year,
            widget::signed(change),
            outcome.report.messages.len(),
            if fought == 0 { String::new() } else { format!(" - {fought} BATTLE") }
        );
        // **`Turn_Tick`'s phase 7 fades the screen the instant `Season_Advance`
        // returns**, and this is that instant. `FUN_004B0CB4(_, 1, _)` down to
        // a quarter, the seasonal art reloaded in the dark, `FUN_0049A3E6`'s
        // `FUN_004B0CB4(_, 0, _)` back up. See [`l2_view::fade`] and
        // [`Fading`].
        // Phase 7 of `Turn_Tick` (`0x0049A010`) does not read `g_gameOutcome` [V]: a letter ends the game. C346.
        self.fading = Some(Fading { phase: 0, status });
        // FUN_0043AD25 00430000.c:6185 `g_screenId = 0` ends move mode 0x10; the unit stays selected [V]
        self.move_order = None;
        self.scrolled = true;
        Transition::Stay
    }

    pub(super) fn tick_fade(&mut self) -> Transition {
        let Some(mut f) = self.fading.take() else { return Transition::Stay };
        self.scrolled = true;
        f.phase += 1;
        // **`FUN_0049A3E6` — the rolling autosave, and this frame is where the
        // original writes it.** `[V]`:
        //
        // ```c
        // void FUN_0049a3e6(void) {
        //   if (g_screenId == '$') {                      /* 0x24, the bottom  */
        //     DAT_0057c968 = 1; Gfx_LoadCountyMode();     /* the season's art  */
        //     Screen_DrawCampaign(3); FUN_004b14ff(); Gfx_Present(1);
        //     DAT_0056d6a0 = 1; Gfx_MarkAllDirty();
        //     FUN_004b0cb4(0,0,0x5691f0);                 /* and back up       */
        //     Save_RotateAndWrite();
        //   }
        // }
        // ```
        if l2_view::fade::is_darkest(f.phase) {
            self.autosave = true;
        }
        if f.phase < l2_view::fade::PHASES {
            self.fading = Some(f);
            return Transition::Stay;
        }
        self.status = f.status;
        Transition::Stay
    }

    /// **The seasonal art changes in the dark, and that is the job the fade is
    /// doing.** The original's second `FUN_004B0CB4` call site is
    /// `FUN_0049A3E6`, *after* reloading the seasonal art — so the reload
    /// happens between the two calls, inside the dark window. A player who has
    /// played it says the same thing from the other side: the fade *"hides the
    /// season change visuals just abruptly changing"*. Two unrelated sources
    /// meeting is what turns the note in [`l2_view::fade`] from inferred into
    /// confirmed.
    pub(super) fn holding_art_for_the_dark(&self) -> bool {
        matches!(self.fading, Some(Fading { phase, .. }) if phase < l2_view::fade::STEPS)
    }
}
