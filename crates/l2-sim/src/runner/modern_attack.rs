//! Modern controls: whom archers and crossbowmen shoot, and where those pointed at one enemy stand. `[I]` ours, C459. The original sends the unit to one place
//! (`BattleUnit_Order` `0x00479E90`, `Order_StopShortOfTarget` `0x00497437`) and forms it up there `[V]`, men who could shoot already included.

use super::movement::NO_MORE_ROUTES;
use super::*;

/// A man on his way looks for a nearer place this often, in frames. `[I]` ours, C459.
const LOOK_AGAIN: u32 = 64;
/// A man with no place looks again this often. `[I]` ours, C459.
const NO_PLACE: u32 = 8;

impl BattleRunner {
    /// Every man of `unit` has a bow or a crossbow.
    pub(super) fn all_bows(&self, unit: usize) -> bool {
        let members = self.members(unit);
        !members.is_empty() && members.iter().all(|&m| matches!(WEAPON_CLASS[self.fighters[m].troop.index()], 1 | 2))
    }

    /// The living enemy a Modern bow unit was pointed at (`orderedTarget`, `+0x2C`).
    pub(crate) fn picked_enemy(&self, unit: usize) -> Option<usize> {
        let t = self.units.ordered_by(unit).filter(|&t| self.sim.figures[t].is_alive())?;
        (self.engages(unit) && self.all_bows(unit)).then_some(t)
    }

    /// A man at rest shoots to his weapon's full range (`BattleMan_FireMissile` `0x00483337`, `00480000.c:1457`) `[V]`; state 17's is 2 less.
    fn full_range(&self, m: usize) -> i32 {
        WeaponClass::for_troop(self.fighters[m].troop).map_or(0, |c| c.stats().range as i32)
    }

    fn cells_to(&self, t: usize, (x, y): (u8, u8)) -> i32 {
        self.positions.get(t).map_or(i32::MAX, |&(tx, ty)| chebyshev(x as i16, y as i16, tx as i16, ty as i16))
    }

    pub(crate) fn is_in_range(&self, m: usize, t: usize) -> bool {
        self.cells_to(t, (self.fighters[m].x, self.fighters[m].y)) <= self.full_range(m)
    }

    /// He stands with the enemy his unit was pointed at in range, and keeps his place: no comrade swaps with him. `[I]` ours, C459.
    pub(crate) fn shoots_his_pick(&self, m: usize) -> bool {
        self.at_rest(m) && self.picked_enemy(self.unit_of(m)).is_some_and(|t| self.is_in_range(m, t))
    }

    /// The unit goes nowhere as one: no reform, each man is sent by [`Self::press_attack`]. `[I]` ours, C459.
    pub(super) fn stand_down(&mut self, unit: usize) {
        let u = self.units.get(unit);
        let place = self.stop_inside(unit, &[unit], (u.x, u.y));
        let u = self.units.get_mut(unit);
        (u.target_x, u.target_y) = place;
        u.reform = crate::unit::REFORM_INTERVAL;
        u.reform_gate = false;
        for m in self.members(unit) {
            if self.sim.figures[self.fighters[m].sim].state != State::Melee {
                self.stand_here(m);
            }
        }
    }

    pub(super) fn stand_here(&mut self, m: usize) {
        let f = &mut self.fighters[m];
        f.target = (f.x, f.y);
        f.drop_route();
        // `[I]` ours, C459: a new place ends a wait, as an order does.
        (f.barred, f.delay) = (0, 0);
        self.sim.figures[f.sim].state = State::Idle;
    }

    /// A bow unit's men stay where they are at the 500-frame reform, unless one is still walking and no enemy is picked, or the order was to move or hold. `[I]` ours, C459:
    /// state 17 holds off the reform for an AI unit alone (`0x00484BF9`, `00480000.c:1995-1998`) `[V]`.
    pub(crate) fn keeps_its_places(&self, unit: usize) -> bool {
        self.engages(unit)
            && self.modern.modes[unit].attack_move.is_none()
            && !self.units.get(unit).reform_gate
            && self.all_bows(unit)
            && (self.picked_enemy(unit).is_some() || self.nobody_walks(unit))
    }

    /// He is at rest, shooting or in a fight.
    fn stands(&self, m: usize) -> bool {
        self.at_rest(m) || matches!(self.sim.figures[self.fighters[m].sim].state, State::Shooting | State::Melee)
    }

    /// Nobody is on his way or gave up his way (`barred` 4). A man whose fight is over is in state 8 (`BattleMan_StateMelee` `0x004831D8`) `[V]` where he stood.
    pub(super) fn nobody_walks(&self, unit: usize) -> bool {
        let stays = |m: usize| self.stands(m) || self.sim.figures[self.fighters[m].sim].state == State::Chasing;
        self.members(unit).into_iter().all(|m| self.fighters[m].barred < NO_MORE_ROUTES && stays(m))
    }

    /// The picked enemy is dead: nobody walks on to shoot him. `[I]` ours, C459.
    pub(super) fn drop_dead_pick(&mut self, unit: usize) {
        let dead = self.units.ordered_by(unit).is_some_and(|t| !self.sim.figures[t].is_alive());
        if dead && self.all_bows(unit) {
            self.units.get_mut(unit).ordered_target = None;
            self.stand_down(unit);
        }
    }

    /// The man with `t` in range stands and shoots him, in state 5 with `orderedTarget` (`0x00483337`, `00480000.c:1445`) `[V]`; the
    /// others walk, each to the nearest free cell he can shoot from. A man in a hand-to-hand fight stays in it (C441). `[I]` ours, C459.
    pub(super) fn press_attack(&mut self, unit: usize, t: usize) {
        let mut far = Vec::new();
        for m in self.members(unit) {
            let (f, range) = (&self.fighters[m], self.full_range(m));
            let state = self.sim.figures[f.sim].state;
            // Between cells he finishes the step.
            if !matches!(state, State::Shooting | State::Idle | State::Chasing | State::Standing) || !f.progress.free {
                continue;
            }
            let gap = self.cells_to(t, (f.x, f.y));
            if gap > range {
                far.push(m);
            } else if !self.at_rest(m) && (state != State::Idle || self.cells_to(t, f.target) >= gap) {
                self.stand_here(m);
            }
        }
        for m in far {
            let (range, sim) = (self.full_range(m), self.fighters[m].sim);
            // `barred` at 4 is a man no route was found for, who asks no more (`BattleMan_Step` `0x0048F1DD`) `[V]`.
            let on_his_way = self.sim.figures[sim].state == State::Idle && self.fighters[m].barred < NO_MORE_ROUTES && self.cells_to(t, self.fighters[m].target) <= range;
            if (self.tick + m as u32) % if on_his_way { LOOK_AGAIN } else { NO_PLACE } != 0 {
                continue;
            }
            if let Some(cell) = self.shooting_place(m, |c| self.cells_to(t, c) <= range) {
                if !on_his_way || cell != self.fighters[m].target {
                    self.stand_here(m);
                    (self.fighters[m].target, self.fighters[m].just_ordered) = (cell, true);
                }
                continue;
            }
            // Nowhere to shoot him from: at rest he shoots whoever else is in range (`aim_at_ordered`).
            if !self.at_rest(m) {
                self.stand_here(m);
            }
        }
    }

    /// The cell fewest steps from man `m` that `reaches`, with no man standing on it or sent to it, by a way no standing man or engine shuts. `[I]` ours, C459.
    fn shooting_place(&self, m: usize, reaches: impl Fn((u8, u8)) -> bool) -> Option<(u8, u8)> {
        let mut taken = vec![false; DIM * DIM];
        let mut stands = vec![false; DIM * DIM];
        for i in (0..self.fighters.len()).filter(|&i| i != m && self.is_alive(i)) {
            let f = &self.fighters[i];
            taken[f.target.1 as usize * DIM + f.target.0 as usize] = true;
            stands[f.y as usize * DIM + f.x as usize] |= self.stands(i);
        }
        // A route goes round an engine's eight neighbours (`Path_BuildBlockedMap` `0x00471F45`, `00470000.c:909-954`) `[V]`.
        for f in self.fighters.iter().filter(|f| self.marks_cells(f)) {
            for (x, y) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (f.x as i32 + dx, f.y as i32 + dy))) {
                if (0..DIM as i32).contains(&x) && (0..DIM as i32).contains(&y) {
                    stands[y as usize * DIM + x as usize] = true;
                }
            }
        }
        let here = (self.fighters[m].x as i32, self.fighters[m].y as i32);
        let unit = self.unit_of(m);
        let free = |&(x, y): &(i32, i32)| {
            reaches((x as u8, y as u8)) && !taken[y as usize * DIM + x as usize] && (x, y) != here && self.may_be_given(x, y) && self.may_stand(unit, x, y)
        };
        // [I] ours, C458: from inside the castle a garrison's man looks inside it
        let kept_in = self.places_kept_in(unit, (here.0 as i16, here.1 as i16));
        let open = |x: i32, y: i32| !stands[y as usize * DIM + x as usize] && !(kept_in && !self.in_castle(y as usize * DIM + x as usize));
        let cells = self.walkable_within((here.0 as i16, here.1 as i16), open);
        cells.into_iter().find(free).map(|(x, y)| (x as u8, y as u8))
    }

    /// The farthest a man in state 17 (`0x00484BF9`) shoots without walking: `range >> 3 < Dist_Chebyshev + 2` is out (`00480000.c:2025`).
    pub(super) fn bow_reach(&self, i: usize) -> Option<i32> {
        WeaponClass::for_troop(self.fighters[i].troop).map(|c| c.stats().range as i32 - 2)
    }

    /// Each shooting man of a unit held in place takes the ordered enemy while he is in range (`[I]` ours, #530), else the
    /// nearest, chosen again before each shot: `[D]` ours, C452, `BattleMan_FireMissile`'s choice (`0x00483337`,
    /// `00480000.c:1455-1466`) in state 17 (`0x00484BF9`), which holds one target until its slot is freed (`:1999`) and walks
    /// after it `[V]`. `[I]` ours: another at once when his own dies or leaves his range; with nobody in range he keeps target and counter.
    /// `straffed` keeps these men where they stand. A man whose fight is over, whom `BattleMan_StateMelee` (`0x004831D8`)
    /// sends on a chase, shoots again: `[I]` ours, C441.
    pub(super) fn aim_within(&mut self, unit: usize) {
        let ordered = self.units.ordered_by(unit);
        for i in self.members(unit) {
            let sim = self.fighters[i].sim;
            let state = self.sim.figures[sim].state;
            let back = matches!(state, State::Chasing | State::Standing);
            let Some(radius) = self.bow_reach(i).filter(|_| back || state == State::Shooting) else {
                continue;
            };
            let at = (self.fighters[i].x, self.fighters[i].y);
            let near = |t: usize| self.sim.figures[t].is_alive() && self.cells_to(t, at) <= radius;
            let class = WeaponClass::for_troop(self.fighters[i].troop);
            let aims = class.is_some_and(|c| c.stats().aims_at(self.sim.figures[sim].reload_counter));
            let held = self.sim.figures[sim].target.filter(|_| !aims);
            let next = ordered.filter(|&t| near(t)).or_else(|| held.filter(|&t| near(t)));
            if let Some(t) = next.or_else(|| self.missile_target(i, radius)) {
                let f = &mut self.sim.figures[sim];
                f.target = Some(t);
                if back {
                    (f.state, f.straffed) = (State::Shooting, true);
                    self.fighters[i].drop_route();
                }
            }
        }
    }
}
