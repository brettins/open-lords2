//! **`BattleMan_Step`'s blocked arm** (`0x0048F1DD`, the whole of
//! `local_10 == 2 || local_10 == 3`): a man whose step was refused side-steps
//! (`FUN_004904EC`), and only if he cannot, asks the pathfinder — then may
//! give up on the route he is handed (`Path_DetourTooLong`, `0x00472227`).

use crate::pathfind::{self, Outcome, Pos};
use crate::facing::dir_from_delta;
use crate::runner::*;
use crate::*;

#[cfg(test)]
#[path = "tests_sidestep.rs"]
mod tests_sidestep;

/// The swap, its refusals and the wait, tested where they are written.
#[cfg(test)]
#[path = "tests_swap_arm.rs"]
mod tests_swap_arm;

#[cfg(test)]
#[path = "tests_swap_loop.rs"]
mod tests_swap_loop;

#[cfg(test)]
#[path = "tests_engine_route.rs"]
mod tests_engine_route;

#[cfg(test)]
#[path = "tests_digger.rs"]
mod tests_digger;

/// `barred` (`+0x176`) at which a man asks for no more routes (`BattleMan_Step` `0x0048F1DD`) `[V]`.
pub(crate) const NO_MORE_ROUTES: u8 = 4;

impl BattleRunner {
    /// **`FUN_004904EC` (`0x004904EC`) — a blocked man side-steps.** He
    /// re-derives the direction to his target and tries it and its rotations,
    /// five each way ([`crate::movement::side_step_order`]), taking the first
    /// cell `Cell_TryEnter` would let him into. `true` means he moved and no
    /// search happens.
    ///
    /// **Siege engines are excluded**: the `isSiegeEngine` arm of
    /// `BattleMan_Step` goes to `FUN_00491492` and `FUN_004912EC` instead, and
    /// [`Self::engine_step`] is that arm.
    fn side_step(&mut self, i: usize) -> bool {
        let (x, y, target, troop) = {
            let f = &self.fighters[i];
            (f.x, f.y, f.target, f.troop)
        };
        if troop.is_siege() {
            return false;
        }
        if chebyshev(x as i16, y as i16, target.0 as i16, target.1 as i16)
            >= crate::movement::SIDE_STEP_RANGE
        {
            return false;
        }
        // `Dir_FromDelta` (`0x0046F434`) answers 8 for his own cell [V]
        let dir = dir_from_delta(target.0 as i32 - x as i32, target.1 as i32 - y as i32).unwrap_or(8);
        for d in crate::movement::side_step_order(dir) {
            let (dx, dy) = FACING_DELTA[d as usize];
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if !(0..DIM as i32).contains(&nx) || !(0..DIM as i32).contains(&ny) {
                continue;
            }
            if !self.side_step_cell_is_free(i, nx as usize, ny as usize) {
                // `FUN_004904EC` (`0x004904EC`) asks `Cell_TryEnter` for each cell, and its first statement lights a hut (`00490000.c:274`) [V]
                if self.step_lights(i, ny as usize * DIM + nx as usize) {
                    self.bridge_fire_at(nx, ny);
                }
                continue;
            }
            self.fighters[i].facing = d;
            self.enter(i, Pos::new(nx as u8, ny as u8));
            return true;
        }
        false
    }

    /// Answer 1 of **`BattleMan_TryStepDir` (`0x00490616`)** — the only answer
    /// the side-step accepts (`FUN_004904EC`, `00490000.c:114,118`) — with no
    /// side effects: in bounds, empty, passable, within one level. It is the
    /// direction-to-cell wrapper around `Cell_TryEnter` and clamps at the map
    /// edge.
    ///
    /// **A castle cell is refused.** `Cell_TryEnter` answers 5 or 6 there for
    /// the attacker and 1 for the garrison on its own walls; neither 5 nor 6
    /// is a step. `[D]`: it only narrows where a man may shuffle.
    pub(in crate::runner) fn side_step_cell_is_free(&self, i: usize, nx: usize, ny: usize) -> bool {
        let dst = ny * DIM + nx;
        // Cell_TryEnter 0x00490A44 00490000.c:286 `flags & 0x90`
        // [I] ours, C442: a Modern man does not side-step into fire
        if self.no_entry_for(i, dst) || self.occupant[dst].is_some() || self.shuns_fire(i, dst) {
            return false;
        }
        // [I] ours, C458
        if self.leaves_castle(i, dst) {
            return false;
        }
        let src = self.fighters[i].y as usize * DIM + self.fighters[i].x as usize;
        if !crate::movement::can_step_elevation(
            self.field.cells[src].elevation as i32,
            self.field.cells[dst].elevation as i32,
        ) {
            return false;
        }
        let castle = crate::siege::FLAG_WALL | crate::siege::FLAG_KEEP;
        !(self.siege.is_siege && self.field.cells[dst].flags & castle != 0)
    }

    pub(crate) fn request_path(&mut self, i: usize) {
        self.request_path_with(i, true)
    }

    /// As above, with the side-step withheld when `may_side_step` is false. No
    /// caller passes `false` now that the swap arm's refusal is the wait
    /// (`00480000.c:6459-6463`).
    pub(crate) fn request_path_with(&mut self, i: usize, may_side_step: bool) {
        // **`onRoute = 0`, at the head of the arm.** `BattleMan_Step`
        // (`0x0048F1DD`) clears it as the first statement under `local_10 == 2
        // || local_10 == 3`, before `FUN_004904EC`, and again before
        // `BattleMen_SwapPlaces` in the friendly arm. **[V]**, decompiled.
        self.fighters[i].drop_route();
        // **The side-step comes first** — before the cooldown, before `barred`,
        // before any search: `DAT_00554474 = FUN_004904EC(); if (DAT_00554474
        // != 8) local_10 = 1;`, and `local_10 == 1` is the tail that moves him.
        if may_side_step && self.side_step(i) {
            return;
        }
        {
            // `00480000.c:6511-6515`: `holdIt` counts down only here, on a refused frame [V]
            let f = &mut self.fighters[i];
            if f.barred >= NO_MORE_ROUTES {
                return;
            }
            if f.hold > 0 {
                f.hold -= 1;
                return;
            }
        }
        let (start, dest, side) = {
            let f = &self.fighters[i];
            (f.pos(), Pos::new(f.target.0, f.target.1), f.side)
        };

        let mut grid = Grid::open();
        // `Path_BuildElevation` (`0x00471D30`): `g_pathElevation` is cell byte `+4`, all 6400
        // [D] C361: `Battlefield_BuildCastle` runs it before the ruins are laid (`00470000.c:5312`, `:5344`), so its heights are the whole castle's until the next run; ours are the ruins'
        for (c, cell) in self.field.cells.iter().enumerate() {
            grid.elevation[c] = cell.elevation;
        }
        // [D] C351: `Path_BuildStepCost` (`0x00471DA6`) runs at a build, a battle's start and in `Wall_Smash` (`00490000.c:2664`); ours for each request
        grid.step_cost = Grid::build_step_cost(&self.field.cells, self.stone_castle());
        for (c, blocked) in self.blocked.iter().enumerate() {
            if *blocked {
                grid.blocked[c] = true;
            }
        }
        // `Path_BuildTerrainTemplate` (`0x00471C1F`) does not run for a fire [V]; every fire for a Modern man `[I]` ours, C442
        let fires = self.fires_on_route(i);
        for &c in &fires {
            grid.blocked[c] = true;
        }
        if self.keeps_to_castle(i) {
            for c in (0..DIM * DIM).filter(|&c| !self.in_castle(c)) {
                grid.blocked[c] = true; // [I] ours, C458
            }
        }
        // Path_BuildBlockedMap 0x00471F45 00470000.c:899-907 marks same-owner men, not same-side, and tests same unit [V]; ours [D] C328
        for (c, occ) in self.occupant.iter().enumerate() {
            if let Some(o) = occ {
                // [I] ours, C437: a man finds his way through comrades he can trade places with
                if self.fighters[*o as usize].side == side && *o as usize != i && !self.can_trade(i, *o as usize) {
                    grid.occupied[c] = true;
                }
            }
        }

        // Path_BuildBlockedMap 0x00471F45 00470000.c:909-954 [V]
        for f in &self.fighters {
            // [D] C354, B340 fixed: he is routed up to an engine he was sent at
            if self.marks_cells(f) && !self.may_reach_engine(i, f) {
                grid.occupy_around_engine(f.pos());
            }
        }

        // [V] `BattleMan_Step` `00480000.c:6520-6530`: `Path_SearchSiege` in state 9
        let digging = self.sim.figures[self.fighters[i].sim].state == State::FillingMoat;
        // `search` asks `Path_LineIsClear` (`0x004710F2`) before it floods. [D] C351: it counts visits afresh; `Path_Search` (`0x0047095E`) carries rows 51 to 79 over, B5
        let search =
            if digging { grid.walk_siege(start, dest) } else { pathfind::search(&grid, start, dest) };
        let is_siege = self.siege.is_siege;
        let human = self.sim.figures[self.fighters[i].sim].owner_is_human;
        let plays_modern = self.modern.plays(self.sim.figures[self.fighters[i].sim].owner);
        let left_behind = plays_modern && self.all_bows(self.unit_of(i));
        let f = &mut self.fighters[i];
        f.hold = 64;
        f.reroutes = f.reroutes.saturating_add(1);
        // **`Path_DetourTooLong` (`0x00472227`), where the original asks it**:
        //
        // `Outcome::NoSearchNeeded` (a cell beside him) returns an empty cost field, and the
        // original's skipped search leaves `g_pathCost` holding the last
        // search's. Reading 0 there is "not too long", the only reading that
        // does not depend on another figure's leftovers. `[D]`.
        let cost = search.cost.get(dest.y as usize * DIM + dest.x as usize).copied().unwrap_or(0);
        let straight = chebyshev(f.x as i16, f.y as i16, dest.x as i16, dest.y as i16);
        // [D] C351: a Modern besieger keeps his order: a shut inner gate costs 100 of the 150 cap
        let keeps_order = is_siege && plays_modern;
        if !keeps_order && crate::movement::detour_too_long(human, is_siege, f.side, cost, straight) {
            // `00480000.c:6525-6529`: `tgX = mapX; tgY = mapY; return 0` —
            // ahead of the tail, so no `state = 1` and no `delay`; the
            // `holdIt = 64` above is what holds him. **[V]**.
            f.target = (f.x, f.y);
            f.path.clear();
            // [I] ours, C459: `barred` 4 marks a Modern archer left behind, whom the 500-frame reform sends again
            if left_behind {
                f.barred = NO_MORE_ROUTES;
            }
            return;
        }
        match search.outcome {
            // `Path_Extract` (`0x00472392`) answers 150 for a cell beside the man, before it reads the cost: no route, `barred` as it was `[V]`
            _ if pathfind::chebyshev(start, dest) < 2 => {}
            Outcome::Found => {
                let mut path = pathfind::extract(&grid, &search, start, dest);
                path.reverse(); // consumed from the end
                // A way `Path_Extract` cannot read back is 150, `barred` as it was `[V]`; its 0 is `Unreachable`, below
                // `barred` stays: a step clears it (`BattleMan_Step` `0x0048F1DD`, `00480000.c:6582`), a route does not [V]
                if !path.is_empty() {
                    f.path = path;
                }
            }
            Outcome::NoSearchNeeded => {}
            // `00480000.c:6544-6557`: `barred + 1`, then `Path_NearestReachedNear` (`0x0047265D`)
            // and `Path_Extract` to the cell it found; a route under 150 steps is taken (`:6558`).
            Outcome::Unreachable => {
                // [I] ours, C442: while anything burns a Modern man goes on asking, for fire may be what shuts him in; at 4 he would ask no more.
                if !plays_modern || fires.is_empty() {
                    f.barred = f.barred.saturating_add(1);
                }
                // `Path_Extract` (`0x00472392`) answers 150 for a cell beside the man
                // (`00470000.c:1052-1054`), no route.
                // Ablation: `a_man_whose_nearest_reachable_cell_is_beside_him_gets_no_route`.
                let near = pathfind::nearest_reached_near(&grid, &search, start, dest)
                    .filter(|&n| pathfind::chebyshev(start, n) >= 2);
                if let Some(near) = near {
                    let reached = pathfind::Search { outcome: Outcome::Found, cost: search.cost };
                    let mut path = pathfind::extract(&grid, &reached, start, near);
                    path.reverse();
                    if !path.is_empty() && path.len() < pathfind::MAX_WAYPOINTS {
                        self.fighters[i].path = path;
                    }
                }
            }
        }
        // **`00480000.c:6583-6586`, the tail of the blocked arm**: `local_10`
        // still 2 or 3 — `FUN_004904EC` answered 8 and no route came back — is
        // `delayState = state; state = 1; delay = 100`. **[V]**, decompiled.
        //
        // `hold > 0` above answers 0 without this delay, `00480000.c:6516-6518` [V]; `barred >= 4` above does too, `[D]`: the original waits 100 (`:6583`).
        if self.fighters[i].path.is_empty() {
            self.fighters[i].delay = PARK;
        }
    }

    /// **`BattleMan_Step`'s friendly arm** (`0x0048F1DD`,
    /// `00480000.c:6441-6463`) — `local_10 == 0` and not a siege engine:
    ///
    /// ```c
    /// if (other.state != 2 && cur.unit == other.unit) {           /* :6442-6443 */
    ///     cur.onRoute = 0;                                        /* :6444 */
    ///     iVar2 = BattleMen_SwapPlaces();                         /* :6445 */
    ///     if (iVar2 == 2) { other.state = 1; other.delayState = 3;
    ///         other.delay = ((byte)other & 1) + 1;
    ///         other.barred = 0; cur.barred = 0;      return 0; }  /* :6446-6454 */
    ///     if (iVar2 == 0) { cur.delayState = cur.state; cur.state = 1;
    ///         cur.delay = ((byte)other & 1) + 1;     return 0; }  /* :6456-6460 */
    /// }
    /// local_10 = 3;                                               /* :6463 */
    /// ```
    ///
    /// The **wait** is what makes the refusals mean anything: a man whose swap
    /// his own unit refuses stands a frame or two in formation and asks for no
    /// route.
    pub(crate) fn friendly_step(&mut self, i: usize, other: usize, dst: usize) {
        if self.trade_places(i, other) {
            return;
        }
        // [I] ours, C437: two men of one Modern block and one troop swap too; other troops are stepped around.
        let paired = self.fighters[i].troop == self.fighters[other].troop && self.block_mates(i, other);
        // [I] ours, C459: an archer who shoots the enemy he was pointed at keeps his place; the original's `BattleMen_SwapPlaces` (`0x0049005F`) would move him [V].
        let swaps = (self.unit_of(i) == self.unit_of(other) || paired) && !self.shoots_his_pick(other);
        if self.is_alive(other) && swaps {
            // `cur.onRoute = 0`, `00480000.c:6444`, ahead of the call.
            self.fighters[i].drop_route();
            let own = self.fighters[i].y as usize * DIM + self.fighters[i].x as usize;
            match self.swap_verdict(i, other) {
                // [I] ours, C442: no swap that puts a Modern man in fire; C458: nor one that takes him out of his castle
                2 if ![(i, dst), (other, own)].iter().any(|&(m, to)| self.shuns_fire(m, to) || self.leaves_castle(m, to)) => return self.swap_places(i, other),
                0 => {
                    // `cur.state = 1` (`00480000.c:6458`) is [`Fighter::delay`]
                    // here, and `BattleMan_StateDelay` (`0x00482F91`) opens on
                    // `Anim_Stand` — the write `step_one` makes on every later
                    // tick of the wait, made on this one too.
                    self.fighters[i].anim = Motion::Idle;
                    self.fighters[i].delay = (other & 1) as u8 + 1;
                    return;
                }
                _ => {}
            }
        }
        // `local_10 = 3`, `BattleMan_Step` (`0x0048F1DD`) `00480000.c:6463`: the digger's latch, else the side-step and the search.
        self.refuse_step(i, dst)
    }

    /// **`BattleMen_SwapPlaces` (`0x0049005F`) as its answer**: 2 exchange, 0
    /// stand and wait, 1 fall through to the side-step. The refusals in the
    /// original's order.
    fn swap_verdict(&self, i: usize, other: usize) -> u8 {
        // `00490000.c:21-31`: an **AI-owned** blocker is swapped with only
        // inside a siege, and there not by the garrison (`cur.side == 4`) and
        // not by a melee man (`cur.weaponClass == 0`). **[V]**, decompiled.
        if !self.sim.figures[self.fighters[other].sim].owner_is_human
            && (!self.siege.is_siege
                || self.fighters[i].side == SIDE_B
                || WEAPON_CLASS[self.fighters[i].troop.index()] == 0)
        {
            return 1;
        }
        // `00490000.c:32-34`: `cur.troopType == other.troopType &&
        // other.troopType < 7 && cur.troopType < 7`, each failure answering 0.
        let (cur, oth) = (self.fighters[i].troop, self.fighters[other].troop);
        if cur != oth || cur.index() >= 7 || oth.index() >= 7 {
            return 0;
        }
        let state = self.sim.figures[self.fighters[other].sim].state;
        // `00490000.c:35-42`: **states 2, 3 and 8 answer 0.** 2 is the corpse; 8 is
        // `BattleMan_StateChase` (`0x00483E55`, `docs/battle.md` §14.2). **[D]**
        //
        // 3 is `BattleMan_StateWalk` (`0x0048314E`): written by `Formation_SendFigure`
        // (`00480000.c:3887`), left by `BattleMan_StateWalk` only at `stepFlags & 2` (`:1362-1365`), which
        // `BattleMan_Step` sets with no direction left and `onRoute == 0` (`:6601-6602`). So a
        // man blocked between steps holds it [D]. We carry no state 3: `Idle`, off his target
        // and not in state 1 is our reading of it [I], #206. State 1 is `delay`, and `barred`
        // at 4, which the original parks at `:6592-6594` and ours leaves standing. Mid-crossing
        // answers 0 in any state, ahead of the 9 and 17 rows; ours [I].
        let o = &self.fighters[other];
        let parked = o.delay > 0 || o.barred >= NO_MORE_ROUTES;
        let walking = !o.progress.free || (state == State::Idle && !parked && !o.at_target());
        if state == State::Dead || walking || state == State::Chasing {
            return 0;
        }
        // `00490000.c:44-51`: **states 4, 9 and 6 answer 1** — stepped around,
        // never pulled off the cell. 4 is `BattleMan_StateMelee`, 9
        // `BattleMan_StateFillMoat`; 6 is `BattleMan_StateAttackWall`
        // (`0x00483A88`).
        if matches!(state, State::Melee | State::FillingMoat | State::AttackingWall(_)) {
            return 1;
        }
        // `00490000.c:53-56`: `if (cur.tgX == other.tgX && cur.tgY ==
        // other.tgY) { FUN_004928a3(); return 0; }` — two men with one
        // destination are never swapped, and a marching unit is all one
        // target. Ours had this test the other way round: 294 drawn jumps of
        // 32 px in `no_drawn_man_ever_jumps_half_a_cell_in_one_tick`, and the
        // jitter `no_man_alternates_between_two_cells` names. **[V]**.
        if self.fighters[i].target == self.fighters[other].target {
            return 0;
        }
        2
    }
}

/// `delay = 100`, the one tail of `BattleMan_Step`'s blocked and engine arms, `00480000.c:6594`.
pub(super) const PARK: u8 = 100;
