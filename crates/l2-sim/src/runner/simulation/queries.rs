use super::super::*;

impl BattleRunner {
    /// `BattleUnit_Order(unit, x, y, 0, 0, 0)` (`0x00479E90`), the form every AI call site passes. `[V]`
    pub fn order_unit(&mut self, unit: usize, x: u8, y: u8) {
        self.order_full(unit, x, y, None, false, Formation::Keep);
    }

    pub fn order_side(&mut self, side: Side, x: u8, y: u8) {
        for u in 1..=MAX_UNITS {
            if self.units.get(u).is_live() && self.units.get(u).side == side {
                self.order_unit(u, x, y);
            }
        }
    }

    /// `humanControlled` of a side's units and `ownerIsHuman` of its men, as `BattleUnit_Create`
    /// (`0x00480662`) copies both: `Battle_UpdateAllUnits` (`0x00489401`) thinks for a unit without it. `[V]`
    /// The men's copy is `BattleMan_Create`'s (`0x0046E4C8`, `00460000.c:8609-8611`). `[V]`
    /// Changing them in mid-battle is ours, C388, C445. `[D]`
    pub fn set_commander(&mut self, side: Side, human: bool) {
        for u in 1..=MAX_UNITS {
            if self.units.get(u).is_live() && self.units.get(u).side == side {
                self.units.get_mut(u).human = human;
                if !human {
                    // Else `modern_sweep` gives the departed player's queued orders over the computer's.
                    self.modern.modes[u] = Default::default();
                }
            }
        }
        // C383's cell follows who attacks. 13: our stand-in castle, or a siege saved before C383, which keeps its cells.
        if side == SIDE_B && self.ai_field.castle_index != 13 {
            if let Some(cell) = crate::castle::keep_objective(&self.field, human) {
                self.ai_field.castle_objective[0] = cell;
            }
        }
        for f in self.fighters.iter().filter(|f| f.side == side) {
            self.sim.figures[f.sim].owner_is_human = human;
        }
    }

    /// [D] ours, C445: else `modern_sweep` gives a player's queued orders over Autocalc's.
    pub fn drop_queued_orders(&mut self) {
        self.modern.modes.iter_mut().for_each(|m| *m = Default::default());
    }

    /// [D] ours, C445: the computer leads both sides of a field battle, each with its own globals.
    /// `Battle_UpdateStrengthAdvantage` (`0x0047FC01`) weighs its men against a human's, so one set
    /// reads two computer sides as hopelessly weak and both hold back. `first` keeps the set it has.
    /// `multiplayer` is cleared so the reading is jittered: unjittered, two equal armies both read 0 and wait.
    /// The second set draws its own approach lane and rally group, which `Battle_Start` (`0x004778A0`) draws once a battle.
    pub fn lead_both(&mut self, first: Side) {
        let second = other_side(first);
        let owner = |r: &Self, side| r.units.live().map(|u| r.units.get(u)).find(|u| u.side == side).map(|u| u.owner);
        self.ai.owner = owner(self, first);
        self.ai.multiplayer = false;
        let mut ai = Ai::new(self.ai.rng.next_u32() as u64);
        ai.owner = owner(self, second);
        (ai.quirks, ai.season, ai.engagement_budget) = (self.ai.quirks, self.ai.season, self.ai.engagement_budget);
        self.second_ai = Some(ai);
        self.set_commander(SIDE_A, false);
        self.set_commander(SIDE_B, false);
    }

    /// Back to the original's one set, so neither `second_ai` nor `Ai::owner` outlives the call that set them.
    pub fn lead_as_one(&mut self) {
        self.second_ai = None;
        self.ai.owner = None;
    }

    /// `g_aiCommitCounter` of both sets, which makes a cautious army charge (`UnitOrder_FieldFoot`, `0x0048ACD2`). [D] ours, C445.
    pub fn commit_both(&mut self, thoughts: i32) {
        self.ai.commit_counter += thoughts;
        if let Some(second) = &mut self.second_ai {
            second.commit_counter += thoughts;
        }
    }

    pub fn unit_of(&self, fighter: usize) -> usize {
        self.sim.figures[self.fighters[fighter].sim].unit as usize
    }

    pub fn home(&self, side: Side) -> (u8, u8) {
        if side == SIDE_A {
            self.field.home_side0
        } else {
            self.field.home_side4
        }
    }

    /// `Deploy_SlotForUnit` (`0x0048169E`): the `n`-th unit of a side takes the
    /// `n`-th of that side's twelve marker slots.
    ///
    /// The two tables are adjacent in the original's `.data` — side 0's twelve
    /// at `0x00553150` and side 4's twelve at `0x005531B0` — and the routine
    /// **does not bound-check the ordinal**: B8. Fixed, a thirteenth unit shares its own side's first slot. `[D]` ours.
    pub(crate) fn deploy_slot(&self, ordinal: usize, side: Side) -> (u8, u8) {
        let base = if side == SIDE_A { 0 } else { 12 };
        let past = self.ai.quirks.reproduces(l2_net::Quirk::ThirteenthUnitDeploysWithEnemy);
        let idx = if past { (base + ordinal).min(23) } else { base + ordinal % 12 };
        if idx < 12 {
            self.field.deploy_side0[idx]
        } else {
            self.field.deploy_side4[idx - 12]
        }
    }

    /// `FUN_0046E70E` — the placement search `BattleMan_Create` uses.
    pub(crate) fn free_cell_near(&self, x: i32, y: i32) -> Option<(u8, u8)> {
        for radius in 0..20i32 {
            let x0 = (x - radius).max(0);
            let y0 = (y - radius).max(0);
            let x1 = (x + radius + 1).min(DIM as i32);
            let y1 = (y + radius + 1).min(DIM as i32);
            for cy in y0..y1 {
                for cx in x0..x1 {
                    let i = cy as usize * DIM + cx as usize;
                    if self.occupant[i].is_none() && !self.field.cells[i].impassable() {
                        return Some((cx as u8, cy as u8));
                    }
                }
            }
        }
        None
    }

    pub(crate) fn sync_positions(&mut self) {
        self.positions.clear();
        self.positions
            .extend(self.fighters.iter().map(|f| (f.x, f.y)));
    }

    /// `DAT_0053F028` / `DAT_00553C58` — **a side's living men, and the number
    /// the player is looking at.**
    ///
    /// `Battle_CountMenByType` recomputes both every frame, and
    /// `00420000.c:1072` draws them side by side on the battle HUD with
    /// `Ui_DrawNumberRight`. So the two counters that decide the battle are the
    /// two numbers on the screen, which is as good a confirmation as this layer
    /// offers. **[V]**
    pub fn men_of_side(&self, side: Side) -> u32 {
        self.sim
            .figures
            .iter()
            .filter(|f| f.side == side && f.is_alive() && f.troop.index() < 7)
            .map(|f| f.men as u32)
            .sum()
    }

    /// **Is the battle over, and who holds the field** — `FUN_00477DFC`
    /// (`0x00477DFC`), the per-frame outcome test.
    ///
    /// ```c
    /// if (DAT_0056d5c8 == 0) {
    ///     if      (menA < 1) { g_battleLoser = g_battleArmyB; }  /* B holds the field */
    ///     else if (menB < 1) { g_battleLoser = g_battleArmyA; }
    ///     else if (siege)    { ...three more arms... }
    /// } else {                                    /* a side withdrew */
    ///     g_battleLoser = (A.owner == withdrawer) ? B : A;
    /// }
    /// ```
    ///
    /// — remembering that `g_battleLoser` holds the **winner**, which this is a
    /// fourth site to confirm: `FUN_00478419` maps
    /// `g_localPlayer == g_units[g_battleLoser].owner` onto `L2.eng` group 82's
    /// *"won"* pair.
    pub fn conclusion(&self) -> Option<Conclusion> {
        if let Some(side) = self.withdrawn {
            return Some(Conclusion { winner: other_side(side), cause: End::Withdrawal });
        }
        if self.men_of_side(SIDE_B) < 1 {
            return Some(Conclusion { winner: SIDE_A, cause: End::Annihilation });
        }
        if self.men_of_side(SIDE_A) < 1 {
            return Some(Conclusion { winner: SIDE_B, cause: End::Annihilation });
        }
        if self.siege.is_siege {
            // `00470000.c:3344-3369`: the failed-assault arm runs after the
            // break-in arm in the same frame, and its `g_battleLoser` stands.
            if self.ai.breach_score == 0
                && self.ai.siege_engine_count == 0
                && self.siege.failed_assault_ends()
            {
                return Some(Conclusion { winner: SIDE_A, cause: End::AssaultFailed });
            }
            // `:3344-3347`: `g_castleEntered` credits `g_battleArmyA`, side 4.
            if self.siege.broke_in {
                return Some(Conclusion { winner: SIDE_B, cause: End::BrokeIn });
            }
        }
        None
    }

    pub(super) fn assault_repulsed(&mut self) {
        if !self.siege.is_siege
            || self.siege.failed_assault_ends()
            || self.ai.breach_score != 0
            || self.ai.siege_engine_count != 0
        {
            return;
        }
        self.ai.breach_score = ASSAULT_REPEAT_SCORE;
        self.ai.approach_score = ASSAULT_REPEAT_SCORE;
    }

    /// A side leaves the field — `DAT_0056D5C8` and `DAT_005656F8`.
    pub fn withdraw(&mut self, side: Side) {
        self.withdrawn = Some(side);
    }

    pub fn withdrawal(&self) -> Option<Side> {
        self.withdrawn
    }

    /// `g_battleWithdrawal = 0` — `Battle_Resume` (`0x00477C89`),
    /// `00470000.c:3266`. Neither `0x0056D5C8` nor `0x005656F8` is in
    /// `g_saveBlocks` (`0x004DE960`), so a load cannot carry a withdrawal.
    pub fn clear_withdrawal(&mut self) {
        self.withdrawn = None;
    }

    pub fn men_per_figure(&self, side: Side) -> u16 {
        self.men_per_figure[usize::from(side != SIDE_A)]
    }

    /// `g_battleSizeClass`, read by the selection marker `FUN_004BE070`.
    pub fn size_class(&self) -> u8 {
        self.size_class
    }

    /// **The casualty readback.** Living men of `side`, by
    /// [`Troop::index`] — the eleven counts a `g_units` record carries at
    /// `+0x16C`.
    pub fn survivors(&self, side: Side) -> [u32; 11] {
        let mut out = [0u32; 11];
        for f in &self.sim.figures {
            if f.side == side && f.is_alive() && !f.mercenary {
                out[f.troop.index()] += f.men as u32;
            }
        }
        out
    }

    /// The band's living men — `Battle_WriteBackCasualties` (`0x0047F474`):
    /// `if (mercenary) mercMen += men` in place of the troop slot.
    pub fn band_survivors(&self, side: Side) -> u32 {
        let alive = |f: &&crate::Figure| f.side == side && f.is_alive() && f.mercenary;
        self.sim.figures.iter().filter(alive).map(|f| f.men as u32).sum()
    }

    pub fn men(&self, side: Side) -> u32 {
        self.sim.men(side)
    }

    pub fn is_alive(&self, i: usize) -> bool {
        self.sim.figures[self.fighters[i].sim].is_alive()
    }

    /// Battle_UpdateAllMen 0x004822ED 00480000.c:873 skips `owner == 0` and runs state 2
    /// as BattleMan_StateDead; `men` is not read, so a body ordered back to
    /// state 17 steps as a shooter. B267 [V]
    pub fn is_corpse(&self, i: usize) -> bool {
        let f = &self.sim.figures[self.fighters[i].sim];
        f.state == State::Dead || f.owner == 0
    }

    /// **The body has been cleared away** — the corpse state has counted
    /// `+0x173` out and the original frees the record here. Ours keeps the
    /// index, so nothing may draw it from this frame on.
    ///
    /// This is what stops a spent pot of oil holding its pouring picture for
    /// the rest of the battle: `FUN_0047A814` puts it in state 2, and state 2
    /// runs out. `docs/battle.md` §17.8.
    pub fn corpse_gone(&self, i: usize) -> bool {
        let f = &self.fighters[i];
        f.anim == Motion::Dying && f.corpse > CORPSE_FRAMES
    }

    pub fn living(&self, side: Side) -> usize {
        self.sim.living(side)
    }

    pub fn is_decided(&self) -> bool {
        self.sim.is_decided()
    }

}
