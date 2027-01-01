//! A castle's wooden huts (surface 7) and the fire they make: `docs/battle.md` §17.1, §17.3.

use super::modern_group::GATHER;
use super::*;
use crate::fire::{burns_men, SURFACE_BRIDGE};

impl BattleRunner {
    /// The hut a Modern besieging unit was ordered to burn. Read from `attack_move`: an order to stand, whose
    /// destination is the unit's middle, sets none. `[I]` ours, C442.
    /// In the original an order at a hut finds no slot beside it: `Formation_SlotIsUsable` (`0x0048A672`,
    /// `00480000.c:4167`) refuses ground more than one level under the hut's 2 `[V]`.
    pub(crate) fn ordered_hut(&self, unit: usize) -> Option<usize> {
        let (x, y) = self.modern.modes.get(unit)?.attack_move?;
        let cell = y as usize * DIM + x as usize;
        (self.is_modern(unit) && self.units.get(unit).side == SIDE_B && self.is_hut(cell)).then_some(cell)
    }

    /// A charge or a merge ends an order at a hut. `[I]` ours, C442.
    pub(super) fn forget_hut(&mut self, unit: usize) {
        if self.ordered_hut(unit).is_some() {
            self.modern.modes[unit].attack_move = None;
        }
    }

    /// An engine's place in a group (C437) that falls on a hut goes to the clicked cell: only the click names a hut. `[I]` ours, C442.
    pub(super) fn off_the_huts(&self, at: (u8, u8), dests: &mut [(u8, u8)]) {
        for d in dests {
            if self.is_hut(d.1 as usize * DIM + d.0 as usize) {
                *d = at;
            }
        }
    }

    /// `[I]` ours, C442.
    pub fn may_burn(&self, i: usize, at: (u8, u8)) -> bool {
        self.fighters[i].side == SIDE_B && self.can_light(i) && self.is_hut(at.1 as usize * DIM + at.0 as usize)
    }

    /// An engine lights no hut: `Cell_TryEnterEngineOrtho` (`0x00490FA2`) reads no surface `[V]`.
    fn can_light(&self, i: usize) -> bool {
        self.is_alive(i) && !self.fighters[i].troop.is_siege()
    }

    pub(crate) fn is_hut(&self, cell: usize) -> bool {
        self.siege.is_siege && self.field.cells[cell].surface == SURFACE_BRIDGE
    }

    /// `Cell_TryEnter` (`0x00490A44`, `00490000.c:274-277`): a side-4 man's try at a hut's cell sets it alight, before
    /// the step is refused `[V]`. A Modern man's does not: he burns the hut he was ordered to. `[I]` ours, C442.
    pub(crate) fn step_lights(&self, i: usize, cell: usize) -> bool {
        self.fighters[i].side == SIDE_B
            && self.field.cells[cell].surface == SURFACE_BRIDGE
            && !(self.siege.is_siege && self.is_modern(self.unit_of(i)))
    }

    /// Cells man `i`'s route goes round. A burning hut: `FUN_00485675` (`0x00485675`) opens its cell and rebuilds neither
    /// `g_pathBlockedTemplate` nor `g_pathElevation`, so `Path_Search` still finds the hut there `[V]`.
    /// [D] ours opens it when the fire is out; the original when both maps are next rebuilt, fire or not: a tower docks
    /// (`00490000.c:692`), a wall collapses (`00470000.c:5980`) or a drawbridge falls (`00490000.c:2734`).
    /// Every fire, for a Modern man. `[I]` ours, C442.
    pub(crate) fn fires_on_route(&self, i: usize) -> Vec<usize> {
        let all = self.is_modern(self.unit_of(i));
        let fires = self.missiles.iter().filter(|(_, m)| m.class == missile::CLASS_FIRE);
        fires
            .filter(|(_, m)| all || m.saved_surface == SURFACE_BRIDGE)
            .map(|(_, m)| m.cell_y as usize * DIM + m.cell_x as usize)
            .filter(|&c| burns_men(self.field.cells[c].surface))
            .collect()
    }

    /// A Modern man off the fire does not walk into it. `[I]` ours, C442: `Cell_TryEnter` (`0x00490A44`) tests no fire `[V]`.
    pub(crate) fn shuns_fire(&self, i: usize, cell: usize) -> bool {
        let burns = |c: usize| burns_men(self.field.cells[c].surface);
        let own = self.fighters[i].y as usize * DIM + self.fighters[i].x as usize;
        burns(cell) && !burns(own) && self.is_modern(self.unit_of(i)) && self.fires_on_route(i).contains(&cell)
    }

    /// The first man beside the hut his unit was ordered to burn lights it, and every unit sent there stops. `[I]` ours, C442.
    pub(super) fn burn_ordered_huts(&mut self) {
        for unit in 1..=MAX_UNITS {
            if !self.units.get(unit).is_live() {
                continue;
            }
            let Some(aim) = self.ordered_hut(unit) else { continue };
            let hut = self.hut_cells(aim);
            let beside = self.members(unit).into_iter().filter(|&m| self.can_light(m)).find_map(|m| {
                let f = &self.fighters[m];
                hut.iter().copied().find(|&c| crate::pathfind::chebyshev(f.pos(), Pos::new((c % DIM) as u8, (c / DIM) as u8)) < 2)
            });
            let Some(lit) = beside else { continue };
            let sent: Vec<usize> = (1..=MAX_UNITS)
                .filter(|&u| self.units.get(u).is_live() && self.ordered_hut(u).is_some_and(|c| hut.contains(&c)))
                .collect();
            let places = self.stopping_places(unit, &sent);
            self.bridge_fire_at((lit % DIM) as i32, (lit / DIM) as i32);
            for (u, place) in sent.into_iter().zip(places) {
                self.modern.modes[u].attack_move = None;
                let (x, y) = place.unwrap_or((self.units.get(u).x, self.units.get(u).y));
                self.order_unit(u, x as u8, y as u8);
            }
        }
    }

    /// Each of `units`' place to stop: the units within `GATHER` of `first` as one block, then those near the first one left, and so on.
    /// `[I]` ours, C437.
    fn stopping_places(&self, first: usize, units: &[usize]) -> Vec<Option<(i16, i16)>> {
        let mut places = vec![None; units.len()];
        let mut left: Vec<usize> = units.iter().copied().filter(|&u| self.is_foot(u)).collect();
        let mut seed = Some(first).filter(|f| left.contains(f)).or(left.first().copied());
        while let Some(s) = seed {
            let at = self.units.get(s);
            let near = |u: &usize| chebyshev(self.units.get(*u).x, self.units.get(*u).y, at.x, at.y) as i32 <= GATHER;
            let (group, rest): (Vec<usize>, Vec<usize>) = left.into_iter().partition(near);
            for (k, &u) in units.iter().enumerate().filter(|(_, u)| group.contains(u)) {
                places[k] = self.gather(u, &group, None);
            }
            left = rest;
            seed = left.first().copied();
        }
        places
    }

    fn hut_cells(&self, from: usize) -> Vec<usize> {
        let mut cells = vec![from];
        let mut k = 0;
        while k < cells.len() {
            for n in crate::siege::orthogonal_neighbours(cells[k]) {
                if self.is_hut(n) && !cells.contains(&n) {
                    cells.push(n);
                }
            }
            k += 1;
        }
        cells
    }
}
