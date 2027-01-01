use super::super::*;
use l2_view::fine::Ratio;
use l2_sim::runner::BattleRunner;
use l2_sim::terrain::DIM;
use crate::input::Rect;

impl LiveBattle {
    /// `Battle_Start` (`0x004778A0`)'s tail, in the order it writes: the groups
    /// are cleared, the pause word is set to `0xFFFFFFFF`, the screen becomes
    /// `0x29`, `g_battlePhase` becomes 2, input is armed (`DAT_00568964 = 1`)
    /// and the camera is put at `(0x20, 0x21)`.
    pub fn new(
        runner: BattleRunner,
        attacker: usize,
        defender: usize,
        county: u8,
        castle_level: Option<u8>,
        owner: u8,
        choice_owner: u8,
    ) -> LiveBattle {
        LiveBattle {
            runner,
            attacker,
            defender,
            county,
            castle_level,
            owner,
            choice_owner,
            paused: true,
            cam: (0x20, 0x21),
            wide: l2_view::scene::Wide::NONE,
            mode: Mode::Field,
            drag: None,
            // [D] C357: the original is not seen to clear the last battle's surface
            hover: Hover::default(),
            pointer: (VIEW.w / 2, VIEW.y + VIEW.h / 2),
            pointer_in: false,
            groups: Default::default(),
            charged: 0,
            sallied: false,
            current_unit: 0,
            outcome_ticks: 0,
            order_mark: (0, 0),
            order_mark_ticks: 0,
            skirmish: false,
            conclusion: None,
            autocalc: false,
            scroll_wait: 0,
            redraw: true,
            cries: Vec::new(),
            deferred: false,
            outbox: Vec::new(),
            awaiting: Default::default(),
            controls: crate::game::BattleControls::Classic,
            latched: false,
            announced: false,
            sel: Vec::new(),
            mgroups: Default::default(),
            last_group: None,
            armed: false,
            speed: 0,
            speed_beat: false,
            abandoned: false,
            pan: false,
            forget_surface: false,
        }
    }

    /// **`DAT_0055408C`** — the troop type most of the local player's picked
    /// figures belong to, which is the `unit` `Sound_PlayTroopCry` indexes by.
    ///
    /// `Battle_CountMenByType` (`0x00481B9A`) zeroes eleven counts, adds one per
    /// figure whose `selected == g_localPlayer`, and keeps the first troop whose
    /// count is **strictly** greater than the best so far — so a tie goes to the
    /// lower troop index and nobody picked is 0, peasants. `[V]`. It is rerun by
    /// `Battle_Frame` every frame and by the commit, so the value a cry reads is
    /// the current selection's.
    ///
    /// One difference, `[D]`: the census counts every figure with a non-zero
    /// owner, which includes a dead one still lying on the field, and ours
    /// counts the living.
    pub fn cry_troop(&self) -> u8 {
        let mut count = [0usize; 11];
        for f in self.picked_fighters() {
            count[self.runner.fighters[f].troop.index()] += 1;
        }
        let mut best = 0;
        for (t, &n) in count.iter().enumerate() {
            if count[best] < n {
                best = t;
            }
        }
        best as u8
    }

    /// **`DAT_0053E8BC`** — the fourth of the five panel counters
    /// `BattleUnits_RegroupSelection` (`0x00478987`) writes: how many picked
    /// figures are **boiling oil**, troop type 10. The five buckets are types
    /// 7, 8, 9, 10 and *everything else*, and **all five are zeroed when more
    /// than one bucket is non-empty** — so the counter is non-zero only for a
    /// selection that is nothing but oil. That is what makes the overview
    /// panel's "no oil selected" guard (`BattleMap_Click`, `0x00432443`) mean
    /// *this selection is a pot*: a pot is ordered by pouring downhill, not by
    /// a click on a map two pixels to the cell. `[V]`
    pub(super) fn oil_selected(&self) -> bool {
        let mut bucket = [false; 5];
        for f in self.runner.selected_fighters(self.owner) {
            let i = self.runner.fighters[f].troop.index();
            bucket[if (7..=10).contains(&i) { i - 7 } else { 4 }] = true;
        }
        bucket[3] && bucket.iter().filter(|&&b| b).count() == 1
    }

    pub(crate) fn cry(&mut self, class: u8) {
        let troop = self.cry_troop();
        self.cries.push(Cry { troop, class });
    }

    pub fn screen_id(&self) -> u8 {
        match self.mode {
            Mode::Field => 0x29,
            Mode::Drag => 0x2A,
            Mode::Outcome => 0x2B,
        }
    }

    pub fn is_siege(&self) -> bool {
        self.castle_level.is_some()
    }

    pub fn ground(&self) -> l2_view::scene::Ground {
        l2_view::scene::Ground::for_battle(self.is_siege().then(|| self.runner.stone_castle()))
    }

    /// The outcome banner has had its frames: the screen settles the battle.
    pub fn over(&self) -> bool {
        self.mode == Mode::Outcome && self.outcome_ticks > OUTCOME_FRAMES
    }

    /// The camera, clamped so the viewport never leaves the 80 × 80 field —
    /// `FUN_0047ED34`, which `BattleMap_Click`, `Battle_RecallGroup` and `Battle_Frame` call.
    pub(crate) fn clamp_cam(&mut self) {
        let c = self.wide.camera(self.cam.0, self.cam.1);
        self.cam = (c.x as i32, c.y as i32);
    }

    /// C300: the camera for a frame `frame_w` wide. Drawing passes the canvas's
    /// width: under a box the battle is not refitted, so `wide` may be stale.
    /// C291: `zoom` is the seat's, read when drawing for the same reason.
    pub fn camera_at(&self, frame_w: i32, zoom: Ratio) -> l2_view::scene::Camera {
        l2_view::scene::Wide::at(frame_w, zoom).camera(self.cam.0, self.cam.1)
    }

    /// #270: `wide` as drawn at the camera, the layout input reads.
    pub(crate) fn placed(&self) -> l2_view::scene::Wide {
        self.wide.placed(self.cam.0)
    }

    /// C300: `VIEW` from the field's left edge, 0 at 640, for input at the fitted width.
    /// C291: zoomed out past a 1440 frame, only the columns on the 80 cells.
    pub fn view(&self) -> Rect {
        let w = self.placed();
        let r = view_of(w);
        let x0 = r.x.max(w.scale.to_frame(w.x(-self.cam.0)));
        let x1 = (r.x + r.w).min(w.scale.to_frame_up(w.x(DIM as i32 - self.cam.0)));
        // #213: the part-row's lines below row 79 are the field's edge, not a cell.
        let y1 = (r.y + r.h).min(w.scale.to_frame_up(w.y(DIM as i32 - self.cam.1)));
        Rect::new(x0, r.y, x1 - x0, y1 - r.y)
    }

    /// C300: refit to a frame `frame_w` wide; the camera keeps the original
    /// window, so the cells under the screen's centre stay there. C291: so does
    /// `zoom`, the seat's.
    pub fn fit(&mut self, frame_w: i32, zoom: Ratio) {
        let wide = l2_view::scene::Wide::at(frame_w, zoom);
        if wide != self.wide {
            let resized = wide.frame_left() != self.wide.frame_left();
            if wide.scale != self.wide.scale && !resized {
                self.zoom_to(wide);
            }
            self.wide = wide;
            self.drag = None;
            if self.mode == Mode::Drag {
                self.mode = Mode::Field;
            }
            // C300: its x was in the old width; held, `update_hover` would read it until the pointer moves or is pressed (#650).
            self.pointer_in &= !resized;
            self.clamp_cam();
            self.redraw = true;
        }
    }

    /// C291: a zoom keeps the cell under the pointer under it; off the field, the
    /// view's middle cell in the middle and any field edge the view showed.
    fn zoom_to(&mut self, to: l2_view::scene::Wide) {
        let (from, v) = (self.wide, self.view());
        let pointed = self.pointer_in && v.contains(self.pointer.0, self.pointer.1);
        let at = if pointed { self.pointer } else { (v.x + v.w / 2, v.y + v.h / 2) };
        let (cx, cy) = self.cell_at(at.0, at.1);
        let mut x = cx as i32 - (to.scale.to_plane(at.0) - to.x(0)).div_euclid(TILE);
        let mut y = cy as i32 - (to.scale.to_plane(at.1) - to.y(0)).div_euclid(TILE);
        let last = DIM as i32 - 1;
        let (left, right) = (self.cam.0 + from.first_whole() <= 0, self.cam.0 + from.last_whole() >= last);
        let (top, bottom) = (self.cam.1 + from.first_row() <= 0, self.cam.1 + from.last_row() >= last);
        if left != right && !pointed {
            x = if left { -to.first_whole() } else { last - to.last_whole() };
        }
        if top != bottom && !pointed {
            y = if top { -to.first_row() } else { last - to.last_row() };
        }
        self.cam = (x, y);
    }

    /// The cell a viewport pixel lands on — `FUN_004BC2A5` / `FUN_004BC2C5`,
    /// which are `(px − origin) / tileSize` and nothing else.
    ///
    /// C291: zoomed out, in the plane at twice the frame's pixels, which is
    /// `(px − origin) / 16` on the frame: `FUN_004BC142`'s other tile size.
    pub fn cell_at(&self, x: i32, y: i32) -> (u8, u8) {
        let w = self.placed();
        let (x, y) = (w.scale.to_plane(x), w.scale.to_plane(y));
        let cx = (self.cam.0 + (x - w.x(0)).div_euclid(TILE)).clamp(0, DIM as i32 - 1);
        let cy = (self.cam.1 + (y - w.y(0)).div_euclid(TILE)).clamp(0, DIM as i32 - 1);
        (cx as u8, cy as u8)
    }

    /// The two rounding rules `FUN_0043C247`'s box uses, which are **not** the
    /// same as [`Self::cell_at`]: the near corner rounds up when it is more than
    /// three quarters of the way into a tile (`FUN_004BC2E5`, `FUN_004BC3AC`)
    /// and the far corner rounds down when it is less than a quarter of the way
    /// in (`FUN_004BC346`, `FUN_004BC40D`). So the box snaps to whole cells with
    /// a quarter-tile of tolerance at each edge. **[V]**
    pub(crate) fn box_corners(&self, a: (i32, i32), b: (i32, i32)) -> ((u8, u8), (u8, u8)) {
        let (w, s) = (self.placed(), self.wide.scale);
        let (x0, x1) = (s.to_plane(a.0.min(b.0)), s.to_plane(a.0.max(b.0)));
        let (y0, y1) = (s.to_plane(a.1.min(b.1)), s.to_plane(a.1.max(b.1)));
        let near = |p: i32, origin: i32, first: i32| {
            let d = p - origin;
            let mut c = d.div_euclid(TILE);
            if d.rem_euclid(TILE) >= TILE / 4 * 3 {
                c += 1;
            }
            c.max(first)
        };
        let far = |p: i32, origin: i32, bound: i32| {
            let d = p - origin;
            let mut c = d.div_euclid(TILE);
            if d.rem_euclid(TILE) < TILE / 4 {
                c -= 1;
            }
            c.min(bound - 1)
        };
        let lx = self.cam.0 + near(x0, w.x(0), w.first());
        let ly = self.cam.1 + near(y0, w.y(0), w.first_row());
        // FUN_004BC346 / FUN_004BC40D cap at the field's 0x50 (DAT_004e6578, DAT_004e6570),
        // not the view's: a box dragged over the panel reaches the camera's column + 19.
        let hx = self.cam.0 + far(x1, w.x(0), DIM as i32);
        let hy = self.cam.1 + far(y1, w.y(0), DIM as i32);
        // B322, BattleMen_SelectInBox 0x00479B58 [V]: the far column is not clamped to the field.
        let c = |v: i32| v.clamp(0, DIM as i32 - 1) as u8;
        ((c(lx), c(ly)), (hx.clamp(0, u8::MAX as i32) as u8, c(hy)))
    }

    /// The pointer is here, moved or pressed: a battle opened under a still mouse gets a press with no move before it (#650).
    /// `Battle_UpdateHover` (`0x0047ED9B`) reads `g_mouseX` every frame, moved or not [V] (`00470000.c:6430`, called at
    /// `004b0000.c:6751`). [D] ours learns the mouse's place from a move or a press
    /// alone, so the hover and the cursor shape wait for one when a battle opens or a man walks under a still mouse.
    pub fn point_at(&mut self, x: i32, y: i32) {
        self.pointer = (x, y);
        self.pointer_in = true;
        self.update_hover();
    }

    /// `Battle_UpdateHover` (`0x0047ED9B`), once a frame.
    ///
    /// // arm: 0x0047ED9B/hover hover
    pub fn update_hover(&mut self) {
        // [I] ours, C272: an arm that can no longer fire is dropped, so a later selection cannot revive it.
        self.armed &= self.is_armed();
        let (x, y) = self.pointer;
        // `Battle_UpdateHover` leaves `g_battleHoverSurface` alone off the field (`00470000.c:6425-6451`) [V] B344; clearing it is [D] C357
        let surface = if self.forget_surface { 0 } else { self.hover.surface };
        self.hover = Hover { surface, ..Hover::default() };
        if !self.pointer_in || !self.view().contains(x, y) {
            return;
        }
        let cell = self.cell_at(x, y);
        let held = self.picked_fighters();
        let picked = held.len();
        let picked_troops = held.into_iter().filter(|&f| !self.runner.fighters[f].troop.is_siege()).count();
        let surface = self.runner.field.at(cell.0 as usize, cell.1 as usize).surface;
        self.hover = Hover {
            on_field: true,
            cell,
            surface,
            woodland: surface == 15,
            ..Hover::default()
        };
        let Some(fig) = self.runner.occupant_of(cell.0, cell.1) else { return };
        let owner = self.runner.fighters[fig].side;
        let mine = self.runner.selected_by(fig) == self.owner
            || self.runner.sim.figures[self.runner.fighters[fig].sim].owner == self.owner;
        let _ = owner;
        if mine {
            if picked > 0 {
                self.hover.friendly_picked = Some(fig);
            } else {
                self.hover.friendly = Some(fig);
            }
        } else if picked > 0 && picked_troops > 0 {
            self.hover.enemy = Some(fig);
        }
    }

    /// `Battle_Frame`'s cursor ladder (`0x004B99C0`), the arm for
    /// `0x28 ≤ g_screenId ≤ 0x2A`.
    ///
    /// // arm: 0x004B99C0/cursor hover
    pub fn cursor(&self) -> Cursor {
        if self.mode == Mode::Drag {
            return Cursor::Arrow;
        }
        // [I] ours, C272: Modern's armed `A` shows the ladder's own attack cursor where a click fires it.
        let (x, y) = self.pointer;
        let aimed = VIEW.contains(x, y) || OVERVIEW.contains(x, y);
        if aimed && self.is_armed() {
            return Cursor::Attack;
        }
        if self.hover.enemy.is_some() {
            return Cursor::Attack;
        }
        let picked = self.picked_count();
        if picked == 0 {
            return if self.hover.friendly.is_some() { Cursor::Select } else { Cursor::Arrow };
        }
        if self.hover.friendly.is_some() || self.hover.friendly_picked.is_some() {
            return Cursor::Select;
        }
        // [I] ours, C442: the ladder's attack cursor over a hut a Modern click burns; the original has no such order.
        if self.hover.on_field && self.aims_at_hut() {
            return Cursor::Attack;
        }
        if self.hover.on_field {
            return Cursor::Move;
        }
        if self.pointer.1 < 0xB8 {
            Cursor::Move
        } else {
            Cursor::Arrow
        }
    }


    /// `Map_ScrollStep` (`0x00431F59`)'s battle half, through
    /// `Map_ScrollThrottle`'s interval.
    ///
    /// `Map_ScrollThrottle` adds 2 to its quotient when `g_screenId == 0x10`,
    /// and the battlefield is not `0x10`, so the battle scrolls at the plain
    /// `((100 − speed) / 10) × 12 + 2` milliseconds. The quantisation to whole
    /// ticks is ours and is the same one `screens/map/mod.rs` documents —
    /// `docs/decisions.md` C60. Without it the battle camera would move 62 cells
    /// a second.
    ///
    /// // arm: 0x00432221/battle-edge-scroll hover-at-edge
    pub fn edge_scroll(&mut self, edge: Option<l2_view::campaign::Dir>, scroll_speed: i32) -> bool {
        let Some(dir) = edge else {
            self.scroll_wait = 0;
            return false;
        };
        if self.scroll_wait > 0 {
            self.scroll_wait -= 1;
            return false;
        }
        // Map_ScrollStep 0x00431F59 in g_battlePhase 2 -> Map_ScrollThrottle 0x004BBBE3 reads g_optScrollSpeed.
        // A battle is never screen 0x10, the map's move order [I].
        self.scroll_wait = crate::screen::pace::scroll_interval_ticks(scroll_speed, false);
        let (dx, dy) = crate::battlefield::cell_step(dir);
        // C291: a step is one cell, two zoomed out. #639 `[D]`: two at an odd scale also,
        // 43 frame pixels at 3 and 38 at 5.
        let (dx, dy) = (dx * self.wide.scale.to_plane_up(1), dy * self.wide.scale.to_plane_up(1));
        let before = self.cam;
        self.cam = (self.cam.0 + dx, self.cam.1 + dy);
        self.clamp_cam();
        self.redraw |= self.cam != before;
        self.cam != before
    }

    /// `FUN_0043C910`'s tail and `BattleMap_Click`'s else-arm both do this:
    pub(crate) fn look_at(&mut self, cell: (u8, u8)) {
        self.cam = (cell.0 as i32 - 7, cell.1 as i32 - 7);
        self.clamp_cam();
        self.redraw = true;
    }

    /// [D] C476: the living figure nearest the middle of them all; the middle itself may be empty ground.
    pub(crate) fn look_at_the_fighting(&mut self) {
        let men: Vec<(i32, i32)> = (0..self.runner.fighters.len())
            .filter(|&i| self.runner.is_alive(i))
            .map(|i| (i32::from(self.runner.fighters[i].x), i32::from(self.runner.fighters[i].y)))
            .collect();
        let n = men.len().max(1) as i32;
        let mid = men.iter().fold((0, 0), |m, f| (m.0 + f.0, m.1 + f.1));
        let off = |f: &&(i32, i32)| (f.0 - mid.0 / n).pow(2) + (f.1 - mid.1 / n).pow(2);
        if let Some(&(x, y)) = men.iter().min_by_key(off) {
            self.look_at((x as u8, y as u8));
        }
    }
}

/// #213, C305 `[D]` ours: `VIEW` to the frame's last line on a wide frame.
fn view_of(w: l2_view::scene::Wide) -> Rect {
    Rect::new(VIEW.x + w.frame_left(), VIEW.y, VIEW.w - w.frame_left(), VIEW.h + w.foot)
}
