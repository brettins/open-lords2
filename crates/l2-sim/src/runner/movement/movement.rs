use super::*;
use crate::facing::dir_from_delta;
use l2_net::Quirk;

#[path = "sidestep.rs"]
mod sidestep;

#[path = "engine.rs"]
mod engine;

#[cfg(test)]
#[path = "tests_march.rs"]
mod tests_march;

#[cfg(test)]
#[path = "tests_route_end.rs"]
mod tests_route_end;
#[cfg(test)]
#[path = "tests_detour.rs"]
mod tests_detour;

#[cfg(test)]
#[path = "tests_step_order.rs"]
mod tests_step_order;
#[cfg(test)]
#[path = "tests_notice.rs"]
mod tests_notice;
#[cfg(test)]
#[path = "tests_engine_reach.rs"]
mod tests_engine_reach;

impl BattleRunner {
    pub(crate) fn next_step(&self, i: usize) -> Option<Pos> {
        let f = &self.fighters[i];
        // `BattleMan_NextPathDir` (`0x00491A34`) reads the waypoint and returns
        // `Dir_FromDelta(mapX, mapY, wpX, wpY)`; `FUN_00491B1F` then moves the
        // man **one cell** that way. Ours returned the waypoint itself, and
        // that was the 32 and 64 px teleports
        // `no_drawn_man_ever_jumps_half_a_cell_in_one_tick` sees.
        let (dx, dy) = match f.path.last() {
            Some(&wp) => (wp.x as i32 - f.x as i32, wp.y as i32 - f.y as i32),
            // [V] `BattleMan_Step` `0x0048F1DD`, `00480000.c:6423`: with `onRoute` clear the direction is the target's
            None => (f.target.0 as i32 - f.x as i32, f.target.1 as i32 - f.y as i32),
        };
        let facing = dir_from_delta(dx, dy)?;
        let (sx, sy) = FACING_DELTA[facing as usize];
        let nx = f.x as i32 + sx;
        let ny = f.y as i32 + sy;
        if !(0..DIM as i32).contains(&nx) || !(0..DIM as i32).contains(&ny) {
            return None;
        }
        Some(Pos::new(nx as u8, ny as u8))
    }


    pub fn battle_size_class(&self) -> u8 {
        self.size_class
    }

    /// Cell_TryEnter 0x00490A44 00490000.c:286-309 lets nobody onto `flags & 0x90` (2) or `0x40`
    /// (0, either side), a raised drawbridge; the path map holds `0x10` and `0x40`, the field the
    /// `0x80` an engine moves (#42) [V]
    pub(crate) fn no_entry(&self, c: usize) -> bool {
        self.blocked[c] || self.field.cells[c].flags & terrain::flag::BLOCKED != 0
    }

    /// [`Self::no_entry`] for man `i`. [D] C354, B340 fixed: he may enter the cells of an engine he [`Self::may_reach_engine`],
    /// unless an engine he may not reach covers them too; `Cell_TryEnter` (`0x00490A44`, `00490000.c:286`) refuses `0x80` to everyone.
    pub(crate) fn no_entry_for(&self, i: usize, c: usize) -> bool {
        if !self.no_entry(c) || self.blocked[c] {
            return self.blocked[c];
        }
        let at = Pos::new((c % DIM) as u8, (c / DIM) as u8);
        let over = || {
            self.fighters.iter().filter(|f| self.marks_cells(f) && crate::pathfind::chebyshev(f.pos(), at) < 2)
        };
        over().next().is_none() || !over().all(|f| self.may_reach_engine(i, f))
    }

    /// An engine whose 3 x 3 carries `0x80`: until `BattleMan_Destroy` (`0x0046EBE4`) frees it, wreck included.
    pub(crate) fn marks_cells(&self, f: &Fighter) -> bool {
        self.sim.figures[f.sim].owner != 0 && fire::is_engine(f.troop)
    }

    /// [D] C354, B340 fixed: a live enemy engine whose 3 x 3 holds man `i`'s destination, or that a man with no missile weapon was pointed at. A missile man's
    /// `target` is one he may have picked himself (`Missile_FindTarget`, `0x004956CC`).
    pub(crate) fn may_reach_engine(&self, i: usize, e: &Fighter) -> bool {
        let f = &self.fighters[i];
        let (man, engine) = (&self.sim.figures[f.sim], &self.sim.figures[e.sim]);
        let dest = Pos::new(f.target.0, f.target.1);
        !self.ai.quirks.reproduces(Quirk::EnginesCannotBeReached)
            && !man.troop.is_siege()
            && engine.is_alive()
            && engine.owner != man.owner
            && (WEAPON_CLASS[f.troop.index()] == 0 && man.target == Some(e.sim)
                || crate::pathfind::chebyshev(e.pos(), dest) < 2)
    }

    pub(crate) fn sync_cell(&mut self, c: usize) {
        let cell = self.field.cells[c];
        self.blocked[c] = cell.path_blocked();
        self.ai_field.surface[c] = cell.surface;
        self.ai_field.elevation[c] = cell.elevation;
    }

    /// ```c
    /// if (surface == 10)   BattleMan_BurnTick(man);
    /// if (surface == 0x11) BattleMan_BurnTick(man);
    /// if (surface == 0x0F && man.ownerIsHuman) DAT_005530E8++;
    /// ```
    ///
    /// `Battle_UpdateAllMen` (`0x004822ED`) filters on `owner != 0` alone
    /// (`00480000.c:873`), so a corpse counts until `BattleMan_Destroy` frees it
    /// **[V]**: no test of state or `men` stands between `:873` and `:889`, and no
    /// death handler writes `ownerIsHuman` (grep of `tools/oracle/decomp`).
    pub(crate) fn update_man(&mut self, i: usize) {
        let (sim, troop, side, cell) = {
            let f = &self.fighters[i];
            (f.sim, f.troop, f.side, f.y as usize * DIM + f.x as usize)
        };
        let surface = self.field.cells[cell].surface;
        if surface == fire::SURFACE_BURNING || surface == fire::SURFACE_WOOD_BURNING {
            let class = self.size_class;
            if fire::burn(&mut self.sim.figures[sim], class, fire::is_engine(troop)) {
                self.sim.cues.burn_death(side);
            }
        }
        if surface == fire::SURFACE_WOODLAND
            && self.sim.figures[sim].owner_is_human
            && self.sim.figures[sim].owner != 0
        {
            self.humans_in_woods += 1;
        }
    }

    pub(crate) fn oil_cross(&mut self, slot: usize) {
        let m = *self.missiles.get(slot);
        let (x, y) = (m.cell_x as i32, m.cell_y as i32);
        let base = m.ticks_flown.wrapping_sub(1).wrapping_mul(0x20);
        for (dx, dy, bias) in fire::OIL_CROSS {
            let (cx, cy) = (x + dx, y + dy);
            if !(0..DIM as i32).contains(&cx) || !(0..DIM as i32).contains(&cy) {
                continue;
            }
            let s = self.field.cells[cy as usize * DIM + cx as usize].surface;
            if s == fire::SURFACE_BRIDGE || s == fire::SURFACE_BURNING {
                continue;
            }
            let c = fire::ignite(&mut self.field, &mut self.missiles, cx, cy, base.wrapping_add(bias), self.ai.quirks);
            c.into_iter().for_each(|c| self.sync_cell(c));
        }
    }

    /// **Pour a pot of oil at a cell** — `FUN_0047A814` (`0x0047A814`).
    ///
    /// ```c
    /// Missile_Spawn(pot.owner, pot.mapX, pot.mapY, x, y);  …class 7…
    /// for (i = 0; i < 4; i++) Missile_Step();
    /// pot.state = 2;
    /// pot.polarDirc = pot.dirc = the longer axis toward (x, y);
    /// FUN_004262CF(3);                                     /* pouroil.wav */
    /// ```
    ///
    /// Its caller tests `owner != 0`, not state (00470000.c:4389), so a spent
    /// pot pours again until its slot is freed. [V]
    pub(crate) fn pour_oil(&mut self, pot: usize, to: (u8, u8)) {
        let sim = self.fighters[pot].sim;
        let from = (self.fighters[pot].x, self.fighters[pot].y);
        let owner = self.sim.figures[sim].owner;
        if let Some(slot) = self.missiles.alloc() {
            *self.missiles.get_mut(slot) = fire::oil_record(owner, sim, from, to);
            for _ in 0..fire::OIL_LAUNCH_STEPS {
                if !self.step_missile(slot) {
                    break;
                }
            }
        }
        {
            let f = &mut self.sim.figures[sim];
            f.state = State::Dead;
            f.opponent = None;
        }
        let facing = fire::pour_facing(from, to);
        self.fighters[pot].polar = facing;
        self.fighters[pot].facing = facing;
        self.sim.cues.oil_pour();
    }

    pub(crate) fn pour_on_order(&mut self, unit: usize, x: i16, y: i16) {
        if unit == 0 || unit > MAX_UNITS || !self.units.get(unit).is_live() {
            return;
        }
        let at = (x.clamp(0, DIM as i16 - 1) as u8, y.clamp(0, DIM as i16 - 1) as u8);
        let dest = self.field.at(at.0 as usize, at.1 as usize).surface;
        for i in 0..self.fighters.len() {
            let sim = self.fighters[i].sim;
            // BattleUnit_Order 0x00479E90 tests owner != 0 before FUN_0047A814 0x0047A814, 00470000.c:4389 [V]
            if self.fighters[i].troop != Troop::Oil
                || self.sim.figures[sim].unit as usize != unit
                || self.sim.figures[sim].owner == 0
            {
                continue;
            }
            let here =
                self.field.cells[self.fighters[i].y as usize * DIM + self.fighters[i].x as usize].surface;
            if fire::order_pours(here, dest) {
                self.pour_oil(i, at);
            }
        }
    }

    /// `Melee_AdjacentEnemyDir` (`0x004972F9`, `00490000.c:2959-2966`): the eight neighbours in facing order
    /// (`g_cellNeighbourOffsets` `0x004D8588`), an enemy by owner at the man's own height, nobody when the man
    /// is on the field's edge. No test of troop type; the callers test `+0x18D`, just ordered. `[V]`
    fn enemies_beside(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let f = &self.fighters[i];
        let (x, y) = (f.x as i32, f.y as i32);
        let inner = 1..DIM as i32 - 1;
        let inside = inner.contains(&x) && inner.contains(&y);
        let mine = self.sim.figures[f.sim].owner;
        let here = self.field.cells[y as usize * DIM + x as usize].elevation;
        FACING_DELTA.iter().filter(move |_| inside).filter_map(move |&(dx, dy)| {
            let c = (y + dy) as usize * DIM + (x + dx) as usize;
            let o = self.occupant[c]? as usize;
            let enemy = self.sim.figures[self.fighters[o].sim].owner != mine;
            (enemy && self.field.cells[c].elevation == here).then_some(o)
        })
    }

    /// The first of [`Self::enemies_beside`], when it is a body. An engine never takes the refused-step arm
    /// (`Cell_TryEnterEngine` `0x00490C59`, `00480000.c:6504`) [V]; [D] ours: nor does it turn to the body for a step (`:6416`)
    pub(crate) fn body_met_first(&self, i: usize) -> Option<usize> {
        let looks = !fire::is_engine(self.fighters[i].troop) && self.sees_neighbours(i);
        let first = if looks { self.enemies_beside(i).next() } else { None };
        first.filter(|&o| self.is_corpse(o))
    }

    /// The first of [`Self::enemies_beside`], when it is a pot of oil.
    pub(crate) fn adjacent_oil(&self, i: usize) -> Option<usize> {
        self.enemies_beside(i).next().filter(|&o| self.fighters[o].troop == Troop::Oil && self.is_alive(o))
    }

    /// `Melee_AdjacentEnemyDir` (`0x004972F9`, `00490000.c:2959`) answers 8 until the first step after an order is past (`+0x18D`). [V]
    fn sees_neighbours(&self, i: usize) -> bool {
        !self.fighters[i].just_ordered
    }

    pub(crate) fn pot_to_strike(&self, i: usize) -> Option<usize> {
        if self.sees_neighbours(i) { self.adjacent_oil(i) } else { None }
    }

    /// **A siege tower docks** — `FUN_00491492` (`0x00491492`), the whole of
    /// its success arm. See [`crate::siege::lay_tower_ramp`] for what it writes.
    ///
    /// ```c
    /// wall.flags = 0;  BattleMan_Destroy(tower);  FUN_004921E5(…);  …frames…
    /// Path_BuildTerrainTemplate();  Path_BuildElevation();
    /// FUN_0048EE46(wall);                       /* a defence post */
    /// g_siegeBreachScore += 3;  g_siegeApproachScore += 4;
    /// FUN_004262CF(0x11);                       /* siegedoc.wav */
    /// ```
    pub(crate) fn dock_tower(&mut self, i: usize) -> bool {
        let (x, y, polar) = {
            let f = &self.fighters[i];
            (f.x as i32, f.y as i32, f.polar)
        };
        let Some((dir, wall)) = crate::siege::tower_dock_site(&self.field, x, y, polar) else {
            return false;
        };
        self.destroy_fighter(i);
        let touched = crate::siege::lay_tower_ramp(&mut self.field, x, y, dir, wall);
        for c in touched {
            self.sync_cell(c);
        }
        self.file_defence_post(wall);
        self.ai.breach_score += crate::siege::DOCK_BREACH_SCORE;
        self.ai.approach_score += crate::siege::DOCK_APPROACH_SCORE;
        self.sim.cues.tower_dock();
        true
    }

    /// `BattleMan_Destroy` (`0x0046EBE4`) — **the figure is gone**, not dead:
    pub(in crate::runner) fn destroy_fighter(&mut self, i: usize) {
        let sim = self.fighters[i].sim;
        {
            let f = &mut self.sim.figures[sim];
            f.men = 0;
            f.hits = 0;
            // BattleMan_Clear 0x0046EB3F zeroes owner +0x2C
            f.owner = 0;
            f.state = State::Dead;
            f.opponent = None;
            f.target = None;
        }
        let cell = self.fighters[i].y as usize * DIM + self.fighters[i].x as usize;
        if self.occupant[cell] == Some(i as u16) {
            self.occupant[cell] = None;
        }
        // 00460000.c:8856 FUN_00491F17 for an engine [V]
        if crate::fire::is_engine(self.fighters[i].troop) {
            let (x, y) = (self.fighters[i].x, self.fighters[i].y);
            self.field.mark_engine(x, y, false);
        }
        let f = &mut self.fighters[i];
        f.anim = Motion::Dying;
        // **[D]** — a substitute, not the original's write. `BattleMan_Destroy`
        // (`0x0046EBE4`) calls `BattleMan_Clear` and never touches `+0x173`; it
        // frees the record outright, and a freed slot cannot be drawn. We keep
        // the slot, so we park the death timer past its bound instead, which is
        // what `corpse_gone` reads and what stops anything drawing this man.
        f.corpse = CORPSE_FRAMES + 1;
        f.path.clear();
    }

    /// `FUN_0048EE46` (`0x0048EE46`) — **append a cell to the defence-post
    /// table**: the first empty of the first nineteen slots, and when all
    /// nineteen are taken, **the twentieth is overwritten**, every time. No
    /// test for a cell already there. `[V]`.
    pub(crate) fn file_defence_post(&mut self, cell: usize) {
        let posts = &mut self.ai_field.defence_posts;
        match posts[..19].iter().position(|&p| p == 0) {
            Some(k) => posts[k] = cell,
            None => posts[19] = cell,
        }
    }

    /// [`fire::bridge_fire`], with the cells it wrote re-derived and the call
    /// heard — `FUN_0048551D` opens with `Sound_PlayFile("dest_ind.wav")`.
    pub(crate) fn bridge_fire_at(&mut self, x: i32, y: i32) {
        let touched = fire::bridge_fire(&mut self.field, &mut self.missiles, x, y, self.ai.quirks);
        for c in touched {
            self.sync_cell(c);
        }
        self.sim.cues.bridge_fire();
    }

    pub(crate) fn opponent_of(&self, i: usize) -> Option<usize> {
        let op = self.sim.figures[self.fighters[i].sim].opponent?;
        self.fighters.iter().position(|f| f.sim == op)
    }

    pub(crate) fn enemy_to_meet(&self, i: usize, engines: bool) -> Option<usize> {
        if self.sees_neighbours(i) { self.adjacent_enemy(i, engines) } else { None }
    }

    /// An enemy's live engine is beside man `i`. [D] C354
    pub(crate) fn engine_to_meet(&self, i: usize) -> bool {
        let engine = |o: usize| self.is_alive(o) && fire::is_engine(self.fighters[o].troop);
        !self.fighters[i].troop.is_siege() && self.sees_neighbours(i) && self.enemies_beside(i).any(engine)
    }

    /// The first live man of [`Self::enemies_beside`]; `engines` admits rams, towers and catapults. `[D]` ours: a pot is
    /// [`Self::adjacent_oil`]'s, a body is [`Self::body_met_first`]'s, and an engine looks for nobody.
    pub(crate) fn adjacent_enemy(&self, i: usize, engines: bool) -> Option<usize> {
        if self.fighters[i].troop.is_siege() {
            return None;
        }
        self.enemies_beside(i).find(|&o| {
            let troop = self.fighters[o].troop;
            self.is_alive(o) && (!troop.is_siege() || engines && fire::is_engine(troop))
        })
    }
}
