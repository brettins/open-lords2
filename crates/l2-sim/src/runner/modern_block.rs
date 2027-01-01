//! Modern controls: the units ordered to one place form one block. `[I]` ours, C437. The original makes the selection one
//! unit (`BattleUnits_RegroupSelection` `0x00478987`) and `Formation_ComputeRect` (`0x0048A1C9`) one rectangle of it `[V]`;
//! Modern keeps the units, so the rectangle is worked out over all of them.

use super::*;
use crate::formation::SLOTS;
use crate::pathfind::levels_allow;
use crate::siege::SURFACE_RAMPART_WALK;

/// The block spreads as far as the original searches. `[I]` ours, C437.
const SPREAD: i32 = formation::RINGS;

/// Columns and rows for `n` men, about twice as wide as deep; `V` turns it. `[I]` ours, C437.
pub(super) fn shape(n: usize, column: bool) -> (i32, i32) {
    let n = n as i32;
    let wide = (1..=n).find(|w| w * w >= 2 * n).unwrap_or(n).max(1);
    let deep = (n + wide - 1) / wide;
    if column { (deep, wide) } else { (wide, deep) }
}

/// The left or top edge of `len` cells centred on `at`, all of them in [`SLOTS`].
pub(super) fn edge(at: i32, len: i32) -> i32 {
    (at - (len - 1) / 2).min(SLOTS.end() + 1 - len).max(*SLOTS.start())
}

impl BattleRunner {
    pub(super) fn is_foot(&self, unit: usize) -> bool {
        self.unit_geometry(unit, &self.members(unit)).0 == 1
    }

    pub(super) fn in_column(&self, units: &[usize]) -> bool {
        units.iter().all(|&u| self.units.get(u).orientation == 1)
    }

    /// The Modern units of one player on their way to, or at, `unit`'s place, when they are two or more. `[I]` ours, C437.
    pub(super) fn block_units(&self, unit: usize) -> Option<Vec<usize>> {
        let dest = self.unit_dest(unit);
        let owner = self.units.get(unit).owner;
        if !self.is_modern(unit)
            || self.dest_is_water(dest)
            || self.attacks_castle(unit)
        {
            return None;
        }
        let of = |u: usize| {
            let s = self.units.get(u);
            s.is_live() && s.owner == owner && s.target_cell == 0 && self.unit_dest(u) == dest && self.is_foot(u)
        };
        let units: Vec<usize> = (1..=MAX_UNITS).filter(|&u| of(u)).collect();
        (units.len() > 1 && units.contains(&unit)).then_some(units)
    }

    /// Two men of one Modern unit, or of units sent to one place. `[I]` ours, C437.
    pub(crate) fn block_mates(&self, i: usize, other: usize) -> bool {
        let (a, b) = (self.unit_of(i), self.unit_of(other));
        self.is_modern(a)
            && self.units.get(a).owner == self.units.get(b).owner
            && self.unit_dest(a) == self.unit_dest(b)
            && !self.attacks_castle(a)
    }

    /// Man `i` of a Modern block meets a comrade of it who stands on the place he was sent to. `[I]` ours, C437.
    pub(crate) fn can_trade(&self, i: usize, other: usize) -> bool {
        let idle = |m: usize| self.is_alive(m) && !self.fighters[m].troop.is_siege() && self.sim.figures[self.fighters[m].sim].state == State::Idle;
        self.block_mates(i, other)
            && idle(i)
            && idle(other)
            && !self.shoots_his_pick(other)
            && self.at_rest(other)
            && self.fighters[i].target != self.fighters[other].target
    }

    /// `i` and `other` swap destinations: `other` walks on to `i`'s, and `i` takes the cell `other` leaves. `[I]` ours, C437.
    /// The original's `BattleMan_Step` (`0x0048F1DD`, `00480000.c:6452`) asks for one unit and `BattleMen_SwapPlaces` (`0x0049005F`) for one
    /// troop, then moves both men, and the comrade pushes back `[V]`.
    pub(crate) fn trade_places(&mut self, i: usize, other: usize) -> bool {
        if !self.can_trade(i, other) {
            return false;
        }
        let (mine, theirs) = (self.fighters[i].target, self.fighters[other].target);
        for (m, target) in [(i, theirs), (other, mine)] {
            let f = &mut self.fighters[m];
            f.drop_route();
            (f.target, f.barred, f.hold) = (target, 0, 0);
        }
        self.fighters[i].anim = Motion::Idle;
        // One count, so he stands 1 to 4 frames (`WAIT_CLOCK`). `[I]` ours, C437.
        self.fighters[i].delay = 1;
        true
    }

    /// `n` cells for `units` round `at`: the rectangle, and where water, walls or other men cut it, the nearest cells a man
    /// can walk to from `at` without leaving it. `None` when there are too few. `[I]` ours, C437: the original refuses the whole
    /// rectangle for one bad cell, one at another elevation than the destination's included (`Formation_RectIsClear` `0x00489F9D`) `[V]`.
    pub(super) fn block_slots(&self, units: &[usize], at: (i16, i16), n: usize) -> Option<Vec<(i32, i32)>> {
        let (wide, deep) = shape(n, self.in_column(units));
        let at = self.nearest_open(at)?;
        let (ox, oy) = (edge(at.0 as i32, wide), edge(at.1 as i32, deep));
        let taken = self.taken_by_others(units);
        let surface = self.field.at(at.0 as usize, at.1 as usize).surface;
        let rampart = surface == SURFACE_RAMPART_WALK;
        // `Formation_SlotIsUsable` (`0x0048A672`): a garrison's search gives no empty open ground `[V]`. `[D]` ours, C437: none
        // at all, so none stands before the wall; it does when
        // the order is to open ground, as a clear rectangle does there.
        let garrison = self.siege.is_siege && self.units.get(units[0]).side == SIDE_A && self.in_castle(at.1 as usize * DIM + at.0 as usize);
        let out = |x: i32, y: i32| (ox - x).max(x - (ox + wide - 1)).max(oy - y).max(y - (oy + deep - 1)).max(0);
        for spread in 0..SPREAD {
            let mut found: Vec<(i32, i32)> = self
                .walkable_within(at, |x, y| out(x, y) <= spread)
                .into_iter()
                .filter(|&(x, y)| {
                    let cell = self.field.at(x as usize, y as usize);
                    // `Formation_SlotIsUsable` (`0x0048A672`): men sent to a rampart stay on it `[V]`
                    self.may_be_given(x, y)
                        && !taken[y as usize * DIM + x as usize]
                        && (!rampart || cell.surface == SURFACE_RAMPART_WALK)
                        && !(garrison && !self.in_castle(y as usize * DIM + x as usize))
                })
                .collect();
            if found.len() < n {
                continue;
            }
            let (cx, cy) = (2 * ox + wide - 1, 2 * oy + deep - 1);
            found.sort_by_key(|&(x, y)| {
                let (dx, dy) = ((2 * x - cx).abs(), (2 * y - cy).abs());
                let ring = out(x, y);
                // [I] ours, C437: inside the rectangle row by row, the last one centred; outside it the nearest first.
                (ring, if ring == 0 { y } else { dx * dx + dy * dy }, dx, y, x)
            });
            found.truncate(n);
            return Some(found);
        }
        None
    }

    /// A cell a man can be sent to. Not one in a fire: `[I]` ours, C442.
    pub(super) fn may_be_given(&self, x: i32, y: i32) -> bool {
        let cell = self.field.at(x as usize, y as usize);
        !cell.impassable() && !crate::fire::burns_men(cell.surface)
    }

    /// `Formation_SlotIsUsable` (`0x0048A672`) refuses a cell any man of another own unit is on `[V]`. `[D]` ours, C437: only one
    /// he stays on or is sent to, so men walking through do not break the block.
    pub(super) fn taken_by_others(&self, units: &[usize]) -> Vec<bool> {
        let mut taken = vec![false; DIM * DIM];
        let Some(owner) = units.first().map(|&u| self.units.get(u).owner) else { return taken };
        for i in (0..self.fighters.len()).filter(|&i| self.is_alive(i) && !units.contains(&self.unit_of(i))) {
            let f = &self.fighters[i];
            if self.sim.figures[f.sim].owner == owner {
                taken[f.target.1 as usize * DIM + f.target.0 as usize] = true;
                taken[f.y as usize * DIM + f.x as usize] |= self.at_rest(i);
            }
        }
        taken
    }

    /// `at`, or the nearest cell to it that is not `path_blocked`. `[I]` ours, C437.
    fn nearest_open(&self, at: (i16, i16)) -> Option<(i16, i16)> {
        let (ax, ay) = (at.0 as i32, at.1 as i32);
        let around = |v: i32| (v - SPREAD).max(*SLOTS.start())..=(v + SPREAD).min(*SLOTS.end());
        let open = around(ay).flat_map(|y| around(ax).map(move |x| (x, y))).filter(|&(x, y)| !self.field.at(x as usize, y as usize).path_blocked());
        open.min_by_key(|&(x, y)| ((x - ax).pow(2) + (y - ay).pow(2), y, x)).map(|(x, y)| (x as i16, y as i16))
    }

    /// The cells a man can walk to from `at` through cells `inside` accepts: not `path_blocked`, one level a step (C334).
    /// `[I]` ours, C437.
    pub(super) fn walkable_within(&self, at: (i16, i16), inside: impl Fn(i32, i32) -> bool) -> Vec<(i32, i32)> {
        let mut seen = vec![false; DIM * DIM];
        let mut cells = vec![(at.0 as i32, at.1 as i32)];
        seen[at.1 as usize * DIM + at.0 as usize] = true;
        let mut next = 0;
        while let Some(&(x, y)) = cells.get(next) {
            next += 1;
            let level = self.field.at(x as usize, y as usize).elevation;
            for (dx, dy) in crate::facing::FACING_DELTA {
                let (nx, ny) = (x + dx, y + dy);
                if !SLOTS.contains(&nx) || !SLOTS.contains(&ny) || !inside(nx, ny) {
                    continue;
                }
                let cell = self.field.at(nx as usize, ny as usize);
                let seen = &mut seen[ny as usize * DIM + nx as usize];
                if !*seen && !cell.path_blocked() && levels_allow(level, cell.elevation) {
                    *seen = true;
                    cells.push((nx, ny));
                }
            }
        }
        cells
    }

    /// [`BattleRunner::reform_unit`] for units ordered to one place. Newly ordered units (`+0x13`) are sent together, keeping
    /// their front-to-back and left-to-right order. A later reform leaves a man his place while it is in the block. `false`
    /// when `unit` is alone, or there is no room. `[I]` ours, C437.
    pub(crate) fn reform_block(&mut self, unit: usize) -> bool {
        let Some(units) = self.block_units(unit) else { return false };
        let dest = self.unit_dest(unit);
        let men: Vec<usize> = units.iter().flat_map(|&u| self.members(u)).collect();
        let Some(mut free) = self.block_slots(&units, dest, men.len()) else { return false };
        let mut loose = Vec::new();
        let mut sent = Vec::new();
        for &m in &men {
            let u = self.unit_of(m);
            let target = (self.fighters[m].target.0 as i32, self.fighters[m].target.1 as i32);
            let kept = free.iter().position(|&s| s == target).filter(|_| !self.units.get(u).reform_gate);
            match kept {
                Some(k) => {
                    free.remove(k);
                    sent.push((m, target));
                }
                None => loose.push(m),
            }
        }
        free.sort_unstable_by_key(|&(x, y)| (y, x));
        loose.sort_by_key(|&m| (self.fighters[m].y, self.fighters[m].x));
        let mut from = 0;
        while from < free.len() {
            let row = free[from..].iter().take_while(|s| s.1 == free[from].1).count();
            loose[from..from + row].sort_by_key(|&m| (self.fighters[m].x, self.fighters[m].y));
            from += row;
        }
        sent.extend(loose.into_iter().zip(free));
        for (m, (x, y)) in sent {
            let u = self.unit_of(m);
            if u == unit || self.units.get(u).reform_gate {
                self.send_figure(u, m, x, y, false);
            }
        }
        for u in units {
            self.units.get_mut(u).reform_gate = false;
        }
        true
    }

    /// The free cell of his block nearest man `i`: [`BattleRunner::rejoin`]'s, C379. `None` when his unit is in none.
    pub(crate) fn block_slot_of(&self, i: usize) -> Option<(i32, i32)> {
        let unit = self.unit_of(i);
        let units = self.block_units(unit)?;
        let men: Vec<usize> = units.iter().flat_map(|&u| self.members(u)).collect();
        let slots = self.block_slots(&units, self.unit_dest(unit), men.len())?;
        self.nearest_unclaimed(i, slots, &self.claimed_by_others(i, &men))
    }
}
