use super::*;
use l2_net::Quirk;

impl BattleRunner {
    /// `FUN_00479A71` (`0x00479A71`) — **clear one player's whole selection**,
    /// and the tail of every other selection verb.
    pub fn clear_selection(&mut self, owner: u8) {
        for f in self.sim.figures.iter_mut() {
            if f.selected == owner {
                f.selected = 0;
            }
        }
    }

    /// `FUN_00479B58` (`0x00479B58`) — **the rubber-band box**.
    ///
    /// **It does not clear first.** `FUN_0043C247` clears and then boxes, in
    /// that order, so the box is always a fresh selection
    /// addition — see [`Self::pick_box`].
    pub fn select_box(&mut self, owner: u8, a: (u8, u8), b: (u8, u8)) {
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
        // B322, BattleMen_SelectInBox 0x00479B58 [V]; past the last row it reads zeroed memory, nothing [I].
        let wraps = self.ai.quirks.reproduces(Quirk::BoxWrapsPastLastColumn);
        let x1 = if wraps { x1 as usize } else { (x1 as usize).min(DIM - 1) };
        for y in y0..=y1.min(DIM as u8 - 1) {
            for x in x0 as usize..=x1 {
                let Some(o) = self.occupant.get(y as usize * DIM + x).copied().flatten() else {
                    continue;
                };
                let sim = self.fighters[o as usize].sim;
                if self.sim.figures[sim].owner == owner {
                    self.sim.figures[sim].selected = owner;
                }
            }
        }
    }

    /// The original has no such entry point on the click path — a box is the
    /// only way a figure is picked — but `FUN_0043C910`, the control-group
    /// recall, restores a *stored selection* by copying ten bytes back over the
    /// live one, which is this, applied to a list.
    pub fn select_figure(&mut self, fighter: usize, owner: u8) {
        let Some(f) = self.fighters.get(fighter) else {
            return;
        };
        let sim = f.sim;
        if self.sim.figures[sim].is_alive() && self.sim.figures[sim].owner == owner {
            self.sim.figures[sim].selected = owner;
        }
    }

    /// `FUN_00478F0B` (`0x00478F0B`) — **narrow the selection to one unit**.
    pub fn narrow_selection(&mut self, owner: u8) {
        let first = (0..self.fighters.len()).find(|&i| {
            let sim = self.fighters[i].sim;
            self.sim.figures[sim].is_alive() && self.sim.figures[sim].selected == owner
        });
        let Some(first) = first else { return };
        let keep = self.sim.figures[self.fighters[first].sim].unit;
        if keep == 0 {
            return;
        }
        for i in 0..self.fighters.len() {
            let sim = self.fighters[i].sim;
            let f = &mut self.sim.figures[sim];
            if f.selected == owner && f.unit != keep {
                f.selected = 0;
            }
        }
    }

    /// `FUN_0043C247` (`0x0043C247`) — **clear, box, and (on the committing
    /// call) regroup**, which is the whole of what a completed drag does.
    ///
    /// The original passes `param_2 = 1` on the release and `0` on every frame
    /// of the drag, and only the `1` runs `FUN_00478987`. So the selection is
    /// recomputed live while the box is being drawn and the *units are only
    /// rearranged once*, when the button comes up.
    pub fn pick_box(&mut self, owner: u8, a: (u8, u8), b: (u8, u8), commit: bool) {
        self.clear_selection(owner);
        self.select_box(owner, a, b);
        if commit {
            self.regroup_selection(owner);
            self.narrow_selection(owner);
        }
    }

    /// `FUN_0043C4C6` (`0x0043C4C6`) — **one click on one banner in the right
    /// column takes that figure out of the selection**, then regroups.
    pub fn deselect_figure(&mut self, fighter: usize) {
        let Some(f) = self.fighters.get(fighter) else {
            return;
        };
        let sim = f.sim;
        let owner = self.sim.figures[sim].owner;
        self.sim.figures[sim].selected = 0;
        self.regroup_selection(owner);
    }

    /// `FUN_00478987` (`0x00478987`) — **the regroup
    /// is simulation state**.
    ///
    /// Returns the unit the player's selection now is — the original's
    /// `DAT_0053E984` — or 0 when nothing is selected.
    pub fn regroup_selection(&mut self, owner: u8) -> usize {
        if owner == 0 {
            return 0;
        }
        let first = (0..self.fighters.len()).find(|&i| {
            let sim = self.fighters[i].sim;
            self.sim.figures[sim].is_alive() && self.sim.figures[sim].selected == owner
        });
        let Some(first) = first else { return 0 };
        let base = self.sim.figures[self.fighters[first].sim].unit as usize;

        let mut split = false;
        for i in 0..self.fighters.len() {
            let sim = self.fighters[i].sim;
            let f = &self.sim.figures[sim];
            if !f.is_alive() {
                continue;
            }
            if f.selected == 0 && f.unit as usize == base {
                split = true;
            }
            if f.selected == owner && f.unit as usize != base {
                split = true;
            }
        }
        if base != 0 {
            self.units.get_mut(base).reform = crate::unit::REFORM_ON_ORDER;
        }
        if !split {
            return base;
        }

        let human = self.units.get(base).human;
        let side = self.units.get(base).side;
        let Some(new) = self.units.create(owner, human, side, 3) else {
            return base;
        };
        self.units.get_mut(new).reform = crate::unit::REFORM_ON_ORDER;
        let mut first_fig = 0u16;
        let mut last_fig = 0u16;
        let mut category = 3u8;
        for i in 0..self.fighters.len() {
            let sim = self.fighters[i].sim;
            if !self.sim.figures[sim].is_alive() || self.sim.figures[sim].selected != owner {
                continue;
            }
            if first_fig == 0 {
                first_fig = i as u16;
            }
            last_fig = i as u16;
            category = if self.is_bow(i) { 1 } else { 3 };
            self.sim.figures[sim].unit = new as u16;
        }
        {
            let u = self.units.get_mut(new);
            u.first = first_fig;
            u.last = last_fig;
            u.category = category;
        }
        self.rebuild_units();
        new
    }

    /// How many of `owner`'s figures are picked — the original's
    /// `DAT_00553078`, which gates every order.
    pub fn selected_count(&self, owner: u8) -> usize {
        (0..self.fighters.len())
            .filter(|&i| {
                let sim = self.fighters[i].sim;
                self.sim.figures[sim].is_alive() && self.sim.figures[sim].selected == owner
            })
            .count()
    }

    /// The picked figures, low index first — the order the banner panel draws
    /// them in and the order `FUN_0043C2A9` hit-tests them in.
    pub fn selected_fighters(&self, owner: u8) -> Vec<usize> {
        (0..self.fighters.len())
            .filter(|&i| {
                let sim = self.fighters[i].sim;
                self.sim.figures[sim].is_alive() && self.sim.figures[sim].selected == owner
            })
            .collect()
    }

    pub fn is_selected(&self, fighter: usize) -> bool {
        self.fighters
            .get(fighter)
            .is_some_and(|f| self.sim.figures[f.sim].selected != 0)
    }

    pub fn selected_by(&self, fighter: usize) -> u8 {
        self.fighters
            .get(fighter)
            .map_or(0, |f| self.sim.figures[f.sim].selected)
    }

    /// `FUN_0043C634` (`0x0043C634`) → `BattleUnit_Order` — **the click that
    /// gives an order**.
    ///
    /// The original orders exactly one unit, `DAT_0053E984`, because
    /// [`Self::regroup_selection`] has already made the selection be one unit.
    ///
    /// `woodland` is the original's fifth argument, `DAT_0053E874`. See
    /// [`Self::order_full`] — it is not "from a player" whatever
    /// `docs/symbols.json` calls it.
    pub fn order_selected(
        &mut self,
        owner: u8,
        x: u8,
        y: u8,
        target: Option<usize>,
        woodland: bool,
    ) -> bool {
        // `Battle_OrderSelection` orders without a regroup (`00430000.c:7318`), so bows left behind keep their
        // `reTarg` `[V]`. [D] `NetAct_BattleUnitOrder` (`0x00448137`) does regroup (`:6064`); ours has one rule. C375.
        let Some(&first) = self.selected_fighters(owner).first() else { return false };
        let picked = self.sim.figures[self.fighters[first].sim].unit as usize;
        let reform = self.units.get(picked).reform;
        let unit = self.regroup_selection(owner);
        if unit == 0 {
            return false;
        }
        if unit == picked {
            self.units.get_mut(unit).reform = reform;
        }
        self.order_full(unit, x, y, target, woodland, Formation::Keep);
        true
    }

    /// `FUN_0043C77A` (`0x0043C77A`) — **the `H` and `V` keys**.
    ///
    /// The original reads `DAT_0053E984` directly and does **not** regroup
    /// first; it also plays the acknowledgement cry unconditionally, even when
    pub fn order_formation(&mut self, unit: usize, formation: Formation) {
        if unit == 0 || unit > MAX_UNITS || !self.units.get(unit).is_live() {
            return;
        }
        let (x, y) = {
            let u = self.units.get(unit);
            (
                u.x.clamp(0, DIM as i16 - 1) as u8,
                u.y.clamp(0, DIM as i16 - 1) as u8,
            )
        };
        // [D] C362: `H` and `V` pass the enemy and the woodland flag under the pointer (`00430000.c:7361`).
        self.order_full(unit, x, y, None, false, formation);
    }

    /// `BattleUnit_Order` (`0x00479E90`) with **all six of its arguments**, as
    /// against [`Self::order_unit`], which is the AI's three.
    ///
    /// * **`attackTarget`** — the enemy figure under the cursor. It is stored in
    ///   unit `+0x2C` and read by `BattleMan_FireMissile` (`00480000.c:1445`)
    ///   and the three `Missile_FindTarget*`.
    ///
    /// * **`woodland`** — `DAT_0053E874`, and the name in `docs/symbols.json`
    ///   is wrong. Its only writer is `Battle_UpdateHover`, which sets it when
    ///   the hovered cell's **surface byte is 15** and clears it otherwise, and
    ///   every AI call site passes a literal 0. Its effect is that a missile
    ///   unit of **side 0** ordered onto woodland has `Order_StopShortOfTarget`
    ///   applied. Reported as a correction.
    pub fn order_full(
        &mut self,
        unit: usize,
        x: u8,
        y: u8,
        target: Option<usize>,
        woodland: bool,
        formation: Formation,
    ) {
        self.order_with(unit, x, y, target, woodland, formation, true);
    }

    /// [`Self::order_full`]; `splits` false is the Modern order, which sends a mixed unit whole. `[I]` ours, C375.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::runner) fn order_with(
        &mut self,
        mut unit: usize,
        x: u8,
        y: u8,
        target: Option<usize>,
        woodland: bool,
        formation: Formation,
        splits: bool,
    ) {
        if unit == 0 || unit > MAX_UNITS || !self.units.get(unit).is_live() {
            return;
        }
        l2_net::trace!("call", 0x00479E90, "BattleUnit_Order", unit = unit, x = x, y = y, a = target.map_or(0, |t| self.fighters[t].sim + 1), b = woodland as i64, c = formation.orientation().map_or(0, |o| o as i64 + 1));
        {
            let u = self.units.get_mut(unit);
            // [D] `BattleUnit_Order` never writes `withdrawing`, nor do the player's callers; read for AI units only (`00480000.c:4333`).
            u.withdrawing = false;
            // B278 (#27): [D] `BattleUnit_Order` (`0x00479E90`) never writes `halted`; fixed, an order takes the unit off Mop-Up.
            if !self.ai.quirks.reproduces(Quirk::MopUpIgnoresOrders) {
                u.halted = false;
            }
            if !woodland {
                u.target_cell = 0;
            }
        }
        // :4352. [D] living men only: the original counts a body for its 80 frames, and bows whose last
        // melee man has just died then refuse the order.
        let apart = splits && target.is_some() && self.has_men(unit, true) && self.has_men(unit, false);
        if apart {
            let Some(new) = self.leave_bows(unit) else { return };
            unit = new;
        }
        // [D] `BattleUnit_Order` writes no man's target; ours sends the unit's men at the clicked enemy, but not at a body,
        // whom Charge All (B277) would leave each man with; `Battle_UpdateHover` tests no state [V] C405
        if let Some(t) = target.filter(|&t| self.is_alive(t)) {
            let members = self.members(unit);
            for m in members {
                let sim = self.fighters[m].sim;
                self.sim.figures[sim].target = Some(self.fighters[t].sim);
            }
        } else if !self.ai.quirks.reproduces(Quirk::EnginesCannotBeReached) {
            // [D] C354, B340 fixed: an order with no enemy in it, or a body (C405), clears each man's `target` at an engine, and the unit's `orderedTarget` at one unless it only re-forms (`H`, `V`); `BattleUnit_Order` (`0x00479E90`) writes no man's `target`, and with no enemy empties `orderedTarget` only for a wood (`00470000.c:4361`) [V]
            for m in self.members(unit) {
                let sim = self.fighters[m].sim;
                let engine = |t: usize| fire::is_engine(self.sim.figures[t].troop);
                if self.sim.figures[sim].target.is_some_and(engine) {
                    self.sim.figures[sim].target = None;
                }
            }
            let engine = self.units.ordered_by(unit).is_some_and(|t| fire::is_engine(self.sim.figures[t].troop));
            if engine && formation == Formation::Keep {
                self.units.get_mut(unit).ordered_target = None;
            }
        }
        // **The two arms that pull a missile unit's destination back**, and
        // `targetCell`, `+0x30` — the player's fire arrow. `BattleUnit_Order`
        // (`0x00479E90`) writes `targetCell` only when the hovered cell is
        // woodland, the unit has a live missile figure, it is of side 0, no
        // enemy is under the cursor, and `BattleUnit_Classify` leaves
        // `+0x08 < 5`. `[V]`. Either arm then runs
        // [`Self::pull_back_to_range`] — `Order_StopShortOfTarget` and
        // `Dest_FindReachableNear`.
        let missiles_here = self.has_men(unit, true);
        let side = self.units.get(unit).side;
        let mut dest = (x as i32, y as i32);
        if target.is_some() && missiles_here {
            self.units.get_mut(unit).target_cell = 0;
            if self.classify(unit) < 5 {
                // 00470000.c:4376 [V]; a move order leaves the last one standing
                self.units.get_mut(unit).ordered_target = target.map(|t| self.fighters[t].sim as u16);
                dest = self.pull_back_to_range(unit, dest);
                if let Some(t) = target {
                    let enemy = (self.fighters[t].x as i32, self.fighters[t].y as i32);
                    dest = self.place_inside(unit, dest, enemy); // [I] ours, C458
                }
            }
        } else if woodland && missiles_here && side == SIDE_A {
            self.units.get_mut(unit).target_cell = 0;
            if self.classify(unit) < 5 {
                self.units.get_mut(unit).target_cell = fire::cell_byte_offset(x as i32, y as i32);
                self.units.get_mut(unit).ordered_target = None; // 00470000.c:4361 [V]
                dest = self.pull_back_to_range(unit, dest);
            }
        }
        // The split arm has no pour, and writes `field_0x13 = 1` whatever the surface (:4443) [V]
        if !apart {
            self.pour_on_order(unit, dest.0 as i16, dest.1 as i16);
        }
        // BattleUnit_Order 0x00479E90 00470000.c:4381 reads the surface at the ordered cell,
        // before the facing arm (:4407-4411) moves targX/targY [V].
        let c = |v: i32| v.clamp(0, DIM as i32 - 1) as usize;
        let surface = self.field.at(c(dest.0), c(dest.1)).surface;
        if let Some(o) = formation.orientation() {
            self.units.get_mut(unit).orientation = o;
            let u = self.units.get(unit);
            dest = (u.x as i32, u.y as i32);
        }
        // 00470000.c:4403 `targX = x` then BattleUnit_Order's tail
        self.units.order(&mut self.sim.figures, unit, (dest.0 as i16, dest.1 as i16), (!apart).then_some(surface));
    }

    pub(in crate::runner) fn has_men(&self, unit: usize, bows: bool) -> bool {
        self.members(unit).iter().any(|&m| self.is_bow(m) == bows)
    }

    fn is_bow(&self, m: usize) -> bool {
        WEAPON_CLASS[self.fighters[m].troop.index()] != 0
    }

    /// `BattleUnit_Order`'s last arm (`00470000.c:4417-4450`): the bows of a mixed unit leave the selection and
    /// keep their unit, its destination and any enemy it had; the rest are the new unit it answers, of
    /// category 3. `None` with no free slot. `[V]`
    fn leave_bows(&mut self, unit: usize) -> Option<usize> {
        self.units.interrupt(&mut self.sim.figures, unit);
        // [D] the new unit takes the old one's side: `BattleUnit_Alloc` leaves it 0 here, where
        // `BattleUnits_RegroupSelection` copies it (`00470000.c:3767`). C375.
        let (owner, human, side) = (self.units.get(unit).owner, self.units.get(unit).human, self.units.get(unit).side);
        let (bows, rest): (Vec<usize>, Vec<usize>) = self.members(unit).into_iter().partition(|&m| self.is_bow(m));
        for m in bows {
            let f = &mut self.sim.figures[self.fighters[m].sim];
            if f.selected == owner {
                f.selected = 0;
            }
        }
        let Some(new) = self.units.create(owner, human, side, 3) else {
            self.rebuild_units();
            return None;
        };
        for m in rest {
            self.sim.figures[self.fighters[m].sim].unit = new as u16;
        }
        Some(new)
    }

    /// `BattleUnit_Classify` (`0x0048143B`, `00480000.c:405-449`): an engine's category, then 1 with a bow
    /// among the men, else 3. A garrison's bows, raised as 9 or 10, become 1. `[V]`
    /// `[D]` it scans every slot from the unit's first figure to its last, so another unit's engine numbered
    /// between them counts, and the bows walk to the cell itself with no enemy set; ours reads the unit's own men.
    fn classify(&mut self, unit: usize) -> u8 {
        let troops: Vec<_> = self.members(unit).into_iter().map(|m| self.fighters[m].troop).collect();
        let engine = troops.iter().filter(|t| t.is_siege()).map(|t| crate::unit::CATEGORY_OF_TROOP[t.index()]).min();
        let bows = self.has_men(unit, true);
        let category = engine.unwrap_or(if bows { 1 } else { 3 });
        self.units.get_mut(unit).category = category;
        category
    }

    /// `FUN_0047A76D` (`0x0047A76D`) — **the charge button**, battle button 3.
    ///
    /// Every one of this player's figures whose troop type is under 7 — so no
    /// siege engine and no oil — goes into free pursuit and its unit is halted,
    /// which switches the every-500-frame reform off. It is **not**
    /// `Order_ChargeNearest` (`0x0048C8AF`), which is the AI's and also clears
    /// the withdraw flag and each man's route and `barred`; this one does neither (`00470000.c:4471-4476`).
    ///
    /// The button that calls it is guarded by a once-per-battle latch
    /// (`DAT_0055322C`),
    pub fn charge_all(&mut self, owner: u8) {
        for i in 0..self.fighters.len() {
            let sim = self.fighters[i].sim;
            if self.sim.figures[sim].owner != owner || self.fighters[i].troop.is_siege() {
                continue;
            }
            let unit = self.sim.figures[sim].unit as usize;
            if unit != 0 && unit <= MAX_UNITS {
                self.units.get_mut(unit).halted = true;
                self.forget_hut(unit);
            }
            self.sim.figures[sim].state = State::Chasing;
            // `state = 8` over state 1 ends a blocked man's wait (`00470000.c:4474`) [V]
            self.fighters[i].delay = 0;
        }
    }

    pub fn occupant_of(&self, x: u8, y: u8) -> Option<usize> {
        if x as usize >= DIM || y as usize >= DIM {
            return None;
        }
        self.occupant[y as usize * DIM + x as usize].map(|o| o as usize)
    }

    /// `BattleUnits_RebuildFromFigures` (`0x00488DFE`) — exposed because
    /// [`Self::regroup_selection`] has to run it after moving figures between
    /// units, and the tick loop's own call is a tick away.
    fn rebuild_units(&mut self) {
        self.units.rebuild_from_figures(&mut self.sim.figures);
    }
}
