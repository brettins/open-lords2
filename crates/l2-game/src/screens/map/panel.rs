use super::*;

impl MapScreen {
    pub fn new() -> MapScreen {
        let view = Viewport::START.clamped(&NEAR);
        MapScreen {
            zoom: NEAR,
            view,
            saved: view,
            orig_col: view.col,
            orig_row: view.row,
            ratio: Ratio::ONE,
            around: Around::ORIGINAL,
            keep_county: false,
            base: Canvas::screen(),
            tags: Tags::screen(),
            frame_w: CANVAS_W,
            built: None,
            painted: None,
            coast: None,
            painted_cells: 0,
            industry_sites: Vec::new(),
            industry_slot: None,
            industry_turn: None,
            minimap: None,
            minimap_slot: None,
            focus: Focus::None,
            status: "CLICK A COUNTY".into(),
            pointer: (CANVAS_W / 2, CANVAS_H / 2),
            scrolled: false,
            walkers: Vec::new(),
            opened: false,
            world: 0,
            flag_tick: 0,
            flag_phase: 0,
            herd_tick: 0,
            herd_phase: 0,
            selected_unit: None,
            move_order: None,
            slider_held: false,
            minimap_mode: MinimapMode::Owner,
            fading: None,
            autosave: false,
            gold_at_turn_start: 0,
            scroll_speed: DEFAULT_SCROLL_SPEED,
            prefs_scroll: DEFAULT_SCROLL_SPEED,
            scroll_wait: 0,
        }
    }

    /// `Minimap_ModeButton` (`0x0043AB76`), button 0…3 of
    /// [`MINIMAP_MODE_BUTTONS`].
    pub(super) fn minimap_mode_button(&mut self, ctx: &mut Ctx, button: usize) {
        if self.minimap_mode == MinimapMode::Owner {
            match MinimapMode::from_button(button) {
                // arm: 0x0043AB76/minimap-mode-set left-press
                Some(mode) => {
                    self.minimap_mode = mode;
                    self.status = format!("MINIMAP {}", minimap_mode_name(mode));
                }
                // arm: 0x0043AB76/minimap-zoom-toggle left-press
                None => self.toggle_zoom(ctx),
            }
        } else if button == 3 {
            // arm: 0x0043AB76/minimap-mode-clear left-press
            self.minimap_mode = MinimapMode::Owner;
            self.status = "MINIMAP OWNERS".into();
        }
    }

    /// **`FUN_00439079` (`0x00439079`)** — a right release anywhere in
    /// `x >= 0x1DE, 0x18 <= y < 0x99` with a minimap overlay up **clears the
    /// overlay and swallows the click**, and does nothing at all when no overlay
    /// is up.
    pub(super) fn clear_minimap_mode(&mut self, x: i32, y: i32) -> bool {
        if x < PANEL_X || !(0x18..0x99).contains(&y) || self.minimap_mode == MinimapMode::Owner {
            return false;
        }
        // arm: 0x00439079/right-clears-minimap-mode right-release
        self.minimap_mode = MinimapMode::Owner;
        self.status = "MINIMAP OWNERS".into();
        true
    }

    pub(super) fn job_row_at(&self, ctx: &Ctx, x: i32, y: i32) -> Option<usize> {
        if !ctx.game.is_players(ctx.game.selected) {
            return None;
        }
        let c = ctx.game.kingdom.counties.get(ctx.game.selected as usize)?;
        county::job_row_at(c, x, y)
    }

    pub fn set_scroll_speed(&mut self, speed: i32) {
        self.scroll_speed = speed.clamp(0, 100);
        self.scroll_wait = 0;
    }

    /// **`Map_ScrollThrottle` (`0x004BBBE3`), in ticks.**
    ///
    /// options-defaults routine at `0x004AE310` is **60**, which is 50 ms,
    /// which is **20 tiles a second**. **[V]** — decoded from the binary.
    /// Screen `0x10` is the move order, two rungs slower (C284).
    pub(super) fn scroll_interval_ticks(&self) -> u32 {
        let move_order = self.mode_screen_id() == Some(0x10);
        crate::screen::pace::scroll_interval_ticks(self.scroll_speed, move_order)
    }

    /// `Map_ScrollStep` (`0x00431F59`), as `Map_EdgeScroll` (`0x00432221`) runs it.
    /// `[D]` ours: the wait counts only frames this map is on top, so it is frozen while a panel is open. #128.
    pub(super) fn scroll_tick(&mut self, game: &crate::Game) {
        // Map_ScrollThrottle 0x004BBBE3 reads g_optScrollSpeed, which screen 0x21 writes.
        if game.prefs.scroll_speed != self.prefs_scroll {
            self.prefs_scroll = game.prefs.scroll_speed;
            self.set_scroll_speed(self.prefs_scroll);
        }
        let every = self.scroll_interval_ticks();
        self.scroll_wait = self.scroll_wait.saturating_sub(1);
        // arm: 0x00432221/map-edge-scroll hover-at-edge
        if self.scroll_wait == 0 && every != u32::MAX {
            if let Some(dir) = game.scroll_dir {
                self.scroll_wait = every;
                if self.scroll(dir) {
                    self.scrolled = true;
                }
            }
        }
    }

    /// One frame of the farm/industry slider: `FUN_00439122`'s body, once the
    /// button is known to be down
    pub(super) fn drag_split(&mut self, ctx: &mut Ctx, x: i32) {
        let id = ctx.game.selected as usize;
        let Some(current) = ctx.game.kingdom.counties.get(id).map(|c| c.industry_share) else {
            return;
        };
        let next = split_from_click(x, current);
        if next != current && ctx.issue(crate::command::SetIndustryShare { county: id, share: next }) {
            self.status = format!("INDUSTRY {next}% FARM {}%", 100 - next);
        }
    }

    /// **Open the map where the player's own county is** — correction C48.
    ///
    /// the last thing `Game_SetupRealmsAndCounties` (`0x0049BD99`) does, after
    /// every realm has its county and its starting garrison, is
    ///
    /// ```c
    /// FUN_00432746(g_playerStartTable[g_localPlayer * 2]);   /* 0x00432746 */
    ///     -> if (county.townTile) { Map_CentreOnTile(county.townTile);
    ///                               g_selectedCounty = county; }
    /// ```
    ///
    /// on the turn-one fixture the near view is eight lattice columns wide and
    /// county 8's town is fourteen columns outside it, so his county, his
    /// merchants
    /// That is the second half of *"I raised an army and nothing appeared"*;
    /// the first half is `l2_kingdom::free_tile::county_tile`, C47.
    ///
    /// The guard is the original's too: `FUN_00432746` does nothing at all when
    /// the county's town tile is zero,
    /// synthetic map in the test suite — stays exactly where `Map_InitMode`
    /// left it.
    pub(super) fn open_on_the_player(&mut self, ctx: &Ctx) {
        self.opened = true;
        self.open_near(ctx);
        let g = &ctx.game;
        // FUN_004976A1 0x004976A1 `Map_SetZoom(g_mapZoom)` [V], whatever the near view found.
        if g.loaded_far {
            match g.loaded_far_view {
                Some((row, col)) => self.show_far_at(row, col),
                None => self.show_far_at(0x0C, 0x0E),
            }
        }
    }

    fn open_near(&mut self, ctx: &Ctx) {
        let g = &ctx.game;
        // FUN_004976A1 0x004976A1: a load keeps the saved g_mapStartRow/Col [V].
        if let Some((row, col)) = g.loaded_view {
            let near = Viewport::new(row, col).clamped(&NEAR);
            (self.orig_row, self.orig_col, self.keep_county) = (near.row, near.col, false);
            self.view = self.centred_view(&self.zoom, near.row);
            self.saved = self.view;
            return;
        }
        let county = if g.is_players(g.selected) {
            g.selected
        } else {
            match g.kingdom.county_ids().into_iter().find(|&c| g.is_players(c as u8)) {
                Some(c) => c as u8,
                None => return,
            }
        };
        let Some(&tile) = Self::town(ctx, county).first() else { return };
        let (x, y) = l2_kingdom::map::coords(tile);
        self.centre_on_tile(x as usize, y as usize);
        self.saved = self.view;
    }

    /// C320: a world that arrives with a view reopens the map there; the screen then publishes
    /// the near view a save keeps. A world with none (a resync) leaves the map alone.
    pub(super) fn follow_the_load(&mut self, ctx: &mut Ctx) {
        let g = &mut ctx.game;
        if self.world != g.worlds {
            self.world = g.worlds;
            if g.loaded_view.is_some() || g.loaded_far {
                self.opened = false;
                self.set_zoom(ctx, NEAR);
            }
        }
        if !self.opened {
            self.open_on_the_player(&Ctx { game: ctx.game, assets: ctx.assets });
        }
        self.set_zoom(ctx, self.zoom.base());
        let g = &mut ctx.game;
        (g.loaded_view, g.loaded_far, g.loaded_far_view) = (None, false, None);
        let near = self.original_view();
        g.map_near_view = Some((near.row, near.col));
    }
}
