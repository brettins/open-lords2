use super::super::*;

impl BattleRunner {
    /// `Melee_ChooseChaseTarget` (`0x004954DD`): lowest score wins, where the
    /// score is the Chebyshev distance, **halved** if the enemy carries a
    /// missile weapon, plus that enemy's `targeted` count. No range limit at
    /// all, and siege engines are never chosen.
    pub(crate) fn chase_target(&self, i: usize) -> Option<usize> {
        let me = self.fighters[i].sim;
        let mine = self.sim.figures[me].owner;
        let (mx, my) = (self.fighters[i].x as i16, self.fighters[i].y as i16);
        let mut best: Option<(i32, usize)> = None;
        for j in 0..self.fighters.len() {
            let sim = self.fighters[j].sim;
            let f = &self.sim.figures[sim];
            if !f.is_alive() || f.owner == mine || f.owner == 0 || f.troop.is_siege() {
                continue;
            }
            let mut score = chebyshev(mx, my, self.fighters[j].x as i16, self.fighters[j].y as i16);
            if WEAPON_CLASS[f.troop.index()] != 0 {
                score /= 2;
            }
            // 00490000.c:2031 `local_c + (char)targeted`: read signed [V]
            score += f.targeted as i8 as i32;
            if best.is_none_or(|(bs, _)| score < bs) {
                best = Some((score, sim));
            }
        }
        best.map(|(_, j)| j)
    }

    /// Man `i` meets `other`: `BattleMan_Step` (`0x0048F1DD`) calls `BattleUnit_JoinMelee` for his unit, and for the other's with
    /// `both` (`00480000.c:6489`) [V]. [D] ours, C354, B340 fixed: not over an engine, which free pursuit never picks.
    /// So `:6340` does not run either: a withdrawing unit that meets an engine stays withdrawing until its next order.
    pub(crate) fn contact(&mut self, i: usize, other: usize, both: bool) {
        if !self.ai.quirks.reproduces(Quirk::EnginesCannotBeReached) && fire::is_engine(self.fighters[other].troop) {
            return;
        }
        self.join_melee(self.unit_of(i));
        if both {
            self.join_melee(self.unit_of(other));
        }
    }

    /// `BattleUnit_JoinMelee`: contact drops the rest of an AI unit into free
    /// pursuit. **[D]** `docs/battle-ai.md` §4.2 — skipped for a human unit, a
    /// missile unit, or a unit holding an order lock, which is the single
    /// biggest visible difference between how the two sides fight.
    pub(crate) fn join_melee(&mut self, unit: usize) {
        if unit == 0 || unit > MAX_UNITS {
            return;
        }
        let u = *self.units.get(unit);
        // BattleUnit_JoinMelee 0x0048F079 skips `human`; a Modern seat's engaging unit does not (Q271 `sc2`, C272).
        let player = u.human && !self.engages(unit);
        if !u.is_live() || player || self.is_bow_unit(unit) || u.order_lock != 0 {
            return;
        }
        // `g_battleUnits[unit].withdrawing = 0` — 0x0048F079, 00480000.c:6340. [V]
        self.units.get_mut(unit).withdrawing = false;
        for j in 0..self.fighters.len() {
            let sim = self.fighters[j].sim;
            let f = &mut self.sim.figures[sim];
            // `[I]` ours, C373: a Modern unit's engines keep their work
            let works = u.human && self.fighters[j].troop.is_siege();
            if f.unit as usize != unit || !f.is_alive() || f.state == State::Melee || works {
                continue;
            }
            f.state = State::Chasing;
            // His target, route and `barred` stay (`00480000.c:6341-6352`) [V]. [I] ours, C376: a Modern unit's men turn at once
            if u.human {
                f.target = None;
                self.fighters[j].drop_route();
                self.fighters[j].barred = 0;
            }
        }
    }

    /// * **A besieger stepping onto a bridge sets it alight.** `Cell_TryEnter`'s
    ///   first statement is `if (surface == 7 && side == 4) FUN_0048551D(cell)`,
    ///   before it has decided anything, and it decides on the flags and height
    ///   it read *before* the fire cleared them. So the fire is lit after the
    ///   decision here, which is the same answer. Engines use
    ///   `Cell_TryEnterEngine`, which has no such test.
    /// BattleMan_Step 0x0048F1DD 00480000.c:6476-6498: JoinMelee for the stepped-at unit only
    /// `if (other.state != 4)` (:6489) [V].
    pub(crate) fn step_at_enemy(&mut self, i: usize, other: usize) {
        let near = self.digger_is_near(i);
        let (a, b) = (self.fighters[i].sim, self.fighters[other].sim);
        let fighting = self.sim.figures[b].state == State::Melee;
        // [V] BattleMan_Step 0x0048F1DD `onRoute = 0`: this man `00480000.c:6484`, the other when `state != 4` (melee) `:6492`
        self.fighters[i].drop_route();
        if !fighting {
            self.fighters[other].drop_route();
        }
        self.contact(i, other, !fighting);
        self.sim.engage_stepped(a, b);
        if near {
            self.aim_at_water(i);
        }
    }

    /// `true` for an engine, and for a man who took the step or struck at what stood on it; `false` for any refusal, side-step or not.
    pub(crate) fn enter(&mut self, i: usize, next: Pos) -> bool {
        let troop = self.fighters[i].troop;
        // BattleMan_TryStepDir 0x00490616 00490000.c:246: `isSiegeEngine` takes Cell_TryEnterEngine
        // 0x00490C59
        if fire::is_engine(troop) {
            self.engine_step(i, next);
            return true;
        }
        let dst = next.y as usize * DIM + next.x as usize;
        let lights = self.step_lights(i, dst);
        let went = self.enter_cell(i, next);
        // The refusal's own side-step may have lit it: `00490000.c:274` reads the surface at each try [V]
        if lights && self.field.cells[dst].surface == fire::SURFACE_BRIDGE {
            self.bridge_fire_at(next.x as i32, next.y as i32);
        }
        went
    }

    fn enter_cell(&mut self, i: usize, next: Pos) -> bool {
        let dst = next.y as usize * DIM + next.x as usize;
        if self.siege.is_siege && self.strike_castle(i, dst) {
            return true;
        }
        // `docs/battle.md` §7: *"a step is only allowed when the two cells'
        // elevations differ by at most 1, unless the destination's elevation is
        // exactly 5"*, marked `[V]`. [`crate::movement::can_step_elevation`]
        // has said so since it was written and **nothing called it** — the
        // pathfinder enforced the rule,
        // walking straight at its target (which is what a figure does when the
        // line is clear, and no search ever runs) climbed cliffs. It is inert
        // on a `.skr` field, where every cell is at elevation 0, and it is the
        // difference between a castle wall and a ramp everywhere else.
        {
            let src = self.fighters[i].y as usize * DIM + self.fighters[i].x as usize;
            let (a, b) =
                (self.field.cells[src].elevation as i32, self.field.cells[dst].elevation as i32);
            if !crate::movement::can_step_elevation(a, b) {
                self.refuse_step(i, dst);
                return false;
            }
        }
        // Cell_TryEnter 0x00490A44 00490000.c:285-286 reads `0x90` only on an empty cell [V]
        let refused = self.no_entry_for(i, dst);
        // [I] ours, C442: a Modern man does not step into fire; C458: nor out of his castle on the way to a place inside
        if self.occupant[dst].is_none() && (refused || self.shuns_fire(i, dst) || self.leaves_castle(i, dst)) {
            self.refuse_step(i, dst);
            return false;
        }
        match self.occupant[dst] {
            None => {
                self.move_into(i, next);
                true
            }
            Some(other) => {
                let other = other as usize;
                if self.fighters[other].side == self.fighters[i].side {
                    // The swap, the wait and the side-step are one arm and are
                    // written together: [`Self::friendly_step`],
                    // `00480000.c:6442-6463`.
                    self.friendly_step(i, other, dst);
                    false
                } else if self.is_alive(other) {
                    // The 999 arm puts a pot in state 4 like anyone; it pours on its own Melee_Tick, step_one [V]
                    self.step_at_enemy(i, other);
                    let facing = self.fighters[i].facing;
                    self.strike(i, facing);
                    true
                } else {
                    self.refuse_step(i, dst);
                    false
                }
            }
        }
    }

    /// `BattleMan_Step` (`0x0048F1DD`, `00480000.c:6504-6507`): `Cell_TryEnter` answered 2 or 3 (an elevation or
    /// blocked-flag refusal, a friend who will not swap, a dead enemy on the cell), or 0 for a
    /// raised drawbridge. A state-9 man
    /// whose refused cell is water (`DAT_004EEA94 == 2`, written before the verdict, `00490000.c:270`)
    /// keeps it as his fill target; any other asks for a route. `[V]`
    pub(crate) fn refuse_step(&mut self, i: usize, dst: usize) {
        let digging = self.sim.figures[self.fighters[i].sim].state == State::FillingMoat;
        if digging && self.field.cells[dst].surface == crate::siege::SURFACE_WATER {
            self.fighters[i].drop_route();
            self.fighters[i].moat_cell = Some(dst as u32);
            self.fighters[i].moat_load = 0;
            return;
        }
        self.request_path(i);
    }

    /// `BattleMan_Step`'s tail, `00480000.c:6581-6588`: `barred = 0; holdIt = 0; stepFlags &= ~1;
    /// walking = 1; FUN_00491B1F(man)`. `FUN_00491B1F` `0x00491B1F` `00490000.c:830` clears an
    /// engine's old 3 x 3 and `:879` marks the new [V].
    pub(crate) fn move_into(&mut self, i: usize, next: Pos) {
        let dst = next.y as usize * DIM + next.x as usize;
        let src = self.fighters[i].y as usize * DIM + self.fighters[i].x as usize;
        if self.occupant[src] == Some(i as u16) {
            self.occupant[src] = None;
        }
        self.occupant[dst] = Some(i as u16);
        if fire::is_engine(self.fighters[i].troop) {
            let (x, y) = (self.fighters[i].x, self.fighters[i].y);
            self.field.mark_engine(x, y, false);
            self.field.mark_engine(next.x, next.y, true);
        }
        let f = &mut self.fighters[i];
        f.x = next.x;
        f.y = next.y;
        // `BattleMan_NextPathDir` 0x00491A34 00490000.c:814
        f.spend_waypoint();
        f.barred = 0;
        f.hold = 0;
        f.progress.begin_crossing();
        self.march(i, true);
    }
}
