use super::super::*;

impl BattleRunner {
    /// **`Missile_Step` does not raise the breach score itself** — the brief
    /// said it did, and it is one level removed. The shot adds one to the cell's
    /// own counter; only when that counter passes
    /// [`missile::WALL_HITS_PER_COLLAPSE`] does the cell collapse,
    /// collapse is what scores. The original's collapse routine
    /// (`FUN_0047DFE0`) then adds **one per orthogonal neighbour that is still
    /// rampart**,
    /// into its end.
    pub(crate) fn strike_wall_with_shot(&mut self, slot: usize, cell: usize) {
        // ```c
        // if (cell.elevation < 4) { shooter.engaged = 0; cell.terrain++;
        //     if (0xF < cell.terrain) Wall_Collapse(cell); FUN_004262CF(0xF); }
        // else                    { shooter.engaged = 1; Sound_PlaySlot(0x10); }
        // ```
        //
        // **A rampart four or more high cannot be shot down**: the shot is not
        // counted,
        // — which `BattleMan_StateEngineFire` (`0x004843BC`) reads as "move to the
        // approach lane and try again". Either arm leaves debris. `[V]`.
        let high = self.field.cells[cell].elevation >= missile::WALL_TOO_HIGH;
        let shooter = self.missiles.get(slot).shooter as usize;
        if let Some(f) = self.sim.figures.get_mut(shooter) {
            f.engaged = high;
        }
        if high {
            self.sim.cues.wall_missed();
        } else {
            self.sim.cues.wall_struck();
            let t = &mut self.field.cells[cell].terrain;
            *t = t.saturating_add(1);
        }
        if !high && self.field.cells[cell].terrain > missile::WALL_DAMAGE_MAX {
            // `Wall_Collapse` (`FUN_0047DFE0`) — surface 9, flags 2, elevation
            // 0, and one point of breach score *and* one of wall damage for
            // each of the four orthogonal neighbours still at
            // [`crate::siege::SURFACE_BAILEY`]. Those two are the *same* count,
            // written in one statement per neighbour — `docs/bugs.md` B69.
            let score = crate::siege::collapse_wall(&mut self.field, &mut self.siege, cell);
            self.rebuild_blocked();
            self.ai.breach_score += score;
            self.ai.approach_score += score;
            // `FUN_0048EE46` files each billed neighbour in the twenty-entry
            // defence-post table the garrison's handlers claim from. It is the
            // table's **only** appender,
            // defence posts at all.
            self.register_defence_posts(cell);
        }
        let m = self.missiles.get_mut(slot);
        m.class = missile::CLASS_DEBRIS;
        m.ttl = missile::DEBRIS_TTL;
        m.sub_steps = 1;
        // `00490000.c:1337` `range + 1000`: the debris never falls short, which would set `engaged` (`:1265`) [V]
        m.range_ticks += 1000;
        m.dx = 0;
        m.dy = 0;
        // `m[+0x0A] -= 0x10; m[+0x0C] -= 0x10;` — the last two statements of
        // the arm. Sixteen thirty-seconds is **half a cell**, so the rubble
// pile is drawn up and left of the masonry it came off
        // centred on it.
        m.x -= missile::DEBRIS_NUDGE;
        m.y -= missile::DEBRIS_NUDGE;
    }

    /// **Lower the drawbridge** — `FUN_00496B9F` (`0x00496B9F`), from the
    /// battlefield's third button.
    ///
    /// // arm: 0x00496B9F/lower-drawbridge left-press
    pub fn lower_drawbridge(&mut self) -> bool {
        if !self.siege.is_siege || !self.drawbridge_lowers() {
            return false;
        }
        let Some(_anchor) = crate::siege::lower_drawbridge(&mut self.field, &mut self.siege) else {
            return false;
        };
        self.ai.approach_score += crate::siege::GATE_BREACH_SCORE;
        self.ai.breach_score += crate::siege::GATE_BREACH_SCORE;
        for (c, cell) in self.field.cells.iter().enumerate() {
            self.blocked[c] = cell.path_blocked();
        }
        self.refresh_ai_surfaces();
        true
    }

    /// **What this siege did to the castle**, for
    /// `Siege_RecordCastleDamage` (`0x004784CA`) on the campaign side.
    pub fn castle_damage(&self) -> crate::siege::CastleDamage {
        crate::siege::CastleDamage {
            moat_filled: self.siege.moat_filled,
            wall_damage: self.siege.wall_damage,
            breach_score: self.ai.breach_score,
            approach_score: self.ai.approach_score,
            ramparts_breached: self.siege.ramparts_breached.min(u8::MAX as u32) as u8,
            gate_open: self.siege.gate_breached,
        }
    }

    /// The field's half of [`Self::castle_damage`], `Castle_SaveRuins` (`0x004AE968`).
    pub fn castle_ruins(&self) -> Vec<u8> {
        crate::siege::read_ruins(&self.field)
    }

    /// `Castle_LoadRuins` (`0x004AEA70`), [`crate::siege::lay_ruins`], then `Path_BuildTerrainTemplate`
    /// (`00470000.c:5345`). `[V]`
    pub(crate) fn lay_ruins(&mut self, saved: &[u8]) {
        for post in crate::siege::lay_ruins(&mut self.field, saved) {
            self.file_defence_post(post);
        }
        self.rebuild_blocked();
    }

    /// `Siege_RestoreCastleDamage` (`0x004787A4`, `00470000.c:3611-3617`): the six numbers. The cells are
    /// [`Self::lay_ruins`]'s. Both accumulators come back non-zero, so the next `Siege_RecordCastleDamage` bills
    /// the same repair again: `docs/bugs.md` `B84`. `[V]`
    pub fn restore_castle_damage(&mut self, d: crate::siege::CastleDamage) {
        self.siege.moat_filled = d.moat_filled;
        self.siege.wall_damage = d.wall_damage;
        self.siege.ramparts_breached = d.ramparts_breached as u32;
        self.siege.gate_breached = d.gate_open;
        self.ai.breach_score = d.breach_score;
        self.ai.approach_score = d.approach_score;
    }

    /// Whether this battlefield has a drawbridge at all — what
    /// `FUN_00496B9F`'s scan is looking for, asked without spending the latch.
    pub fn has_drawbridge(&self) -> bool {
        self.field.cells.iter().any(|c| c.flags & crate::siege::FLAG_DRAWBRIDGE != 0)
    }

    /// **`BattleMan_StateFillMoat` (`0x00483FE1`)** — slot 9 of
    /// `g_manStateTable`, one figure, one frame.
    ///
    /// A moat cell takes fifteen loads: `Battlefield_ClassifySurfaces` (`0x0047E230`) zeroes
    /// byte +0 at `0x0047E254`, and this counts it up to `g_moatFillSteps`, 15. `[V]`
    ///
    /// ```c
    /// if (!latched) {
    ///     if (FUN_004926FB(cur) == 0) { state = 5; }        /* no ditch left  */
    ///     else { Anim_Walk(); BattleMan_Step(0); … }        /* go to the next */
    /// }
    /// ```
    ///
    /// `FUN_004926FB` answers 1 if the figure's own destination is already
    /// water, and otherwise hunts radii 1…19 for a cell that is and **retargets
    /// the figure at it**.
    pub(crate) fn fill_moat_tick(&mut self, i: usize) -> bool {
        let sim = self.fighters[i].sim;
        if self.sim.figures[sim].state != State::FillingMoat {
            return false;
        }
        let unlatch = |s: &mut Self| {
            s.fighters[i].moat_cell = None;
            s.fighters[i].moat_load = 0;
        };
        let Some(cell) = self.fighters[i].moat_cell.map(|c| c as usize) else {
            let (tx, ty) = self.fighters[i].target;
            if self.field.at(tx as usize, ty as usize).surface == crate::siege::SURFACE_WATER {
                return false;
            }
            self.aim_at_water(i);
            return false;
        };
        if self.field.cells[cell].surface != crate::siege::SURFACE_WATER {
            unlatch(self);
            return false;
        }
        // `Anim_Dying` is the animation the original plays here, and this is
        // its only caller in the whole binary — a man bent double over a
        // shovel, reused. **Not the corpse pose**: state 2 runs
        // `Anim_Collapse` and nothing else (`00480000.c:1337`), so the two are
        // different bands of the sheet — [`BattleRunner::shovel`].
        self.shovel(i);
        if self.field.cells[cell].terrain < crate::siege::MOAT_FILL_STEPS {
            let human = self.sim.figures[self.fighters[i].sim].owner_is_human;
            let per_load = if human {
                crate::siege::MOAT_TICKS_PER_LOAD_HUMAN
            } else {
                crate::siege::MOAT_TICKS_PER_LOAD_AI
            };
            self.fighters[i].moat_load = self.fighters[i].moat_load.saturating_add(1);
            if self.fighters[i].moat_load > per_load {
                self.fighters[i].moat_load = 0;
                self.field.cells[cell].terrain += 1;
            }
            return true;
        }
        self.field.cells[cell].terrain = 0;
        let score = crate::siege::fill_moat_cell(&mut self.field, &mut self.siege, cell);
        self.ai.approach_score += score;
        self.blocked[cell] = self.field.cells[cell].path_blocked();
        self.refresh_ai_surfaces();
        unlatch(self);
        true
    }

    /// `FUN_004926FB` (`0x004926FB`) and `FUN_004927FA` (`0x004927FA`): the digger's target becomes the ditch
    /// cell `Siege_FindCellSurface2` finds in the first square of radius 1 to 19 that holds one, and his route and
    /// `barred` stay; with no ditch he stops digging. `[V]`
    pub(crate) fn aim_at_water(&mut self, i: usize) {
        let (x, y) = (self.fighters[i].x as i32, self.fighters[i].y as i32);
        let found = (1..20).find_map(|radius| {
            crate::ai::nearest_in_box(x, y, radius, false, |cx, cy| {
                self.field.at(cx as usize, cy as usize).surface == crate::siege::SURFACE_WATER
            })
        });
        match found {
            Some((cx, cy)) => self.fighters[i].target = (cx as u8, cy as u8),
            // `00480000.c:1730`, `:1741` `state = 5` [V]
            None => self.sim.figures[self.fighters[i].sim].state = State::Standing,
        }
    }
}
