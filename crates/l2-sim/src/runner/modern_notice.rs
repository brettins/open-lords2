//! Which enemies a Modern unit without missiles goes for. `[I]` ours, C430, `docs/battle-controls.md` §8.

use super::*;
use crate::pathfind::levels_allow;
use crate::siege::FLAG_WALL;

impl BattleRunner {
    /// Category 1; 9 and 10 are a garrison's first three missile units (`BattleUnit_Create` `0x00480662`) `[V]`.
    /// `[I]` ours, C430: a Modern player's 9 and 10 shoot and do not charge; `BattleUnit_JoinMelee` (`0x0048F079`) passes over 1 alone `[V]`.
    pub(crate) fn is_bow_unit(&self, unit: usize) -> bool {
        let category = self.units.get(unit).category;
        category == 1 || self.is_modern(unit) && matches!(category, 9 | 10)
    }

    /// The men `chase_target` can pick: alive, not engines or oil, of the other side.
    pub(super) fn living_foes(&self, unit: usize) -> impl Iterator<Item = &Fighter> + '_ {
        let side = self.units.get(unit).side;
        let man = move |f: &&Fighter| {
            !f.troop.is_siege() && f.side != side && self.sim.figures[f.sim].owner != 0
        };
        (0..self.fighters.len()).filter(|&i| self.is_alive(i)).map(|i| &self.fighters[i]).filter(man)
    }

    /// A living enemy man is within `radius` cells of one of the unit's men, and a walk of at most twice as many steps
    /// reaches him. `[I]` ours, C430: `Enemy_NearestUnit(unit, 8|9, 3)` (`0x0048EF45`) measures between the units'
    /// centres, passes over a unit of fewer than 3 figures, and looks through walls and water `[V]`.
    /// A blocked cell stops a man who enters it, not one who stands on it (`Path_Search` `0x0047095E`, `00470000.c:290-295`) `[V]`.
    /// A wall stops a besieger only, and an enemy on it can be fought (`Cell_TryEnter` `0x00490A44`, `00490000.c:285`) `[V]`; men, engines' marks and the keep's door stop nobody here `[I]`.
    /// Fire stops a man off the fire, as `shuns_fire` does: `[I]` ours, C442.
    pub(super) fn foe_near(&self, unit: usize, radius: i32) -> bool {
        let cell = |f: &Fighter| f.y as usize * DIM + f.x as usize;
        let mine = self.members(unit).into_iter().map(|m| &self.fighters[m]);
        let men: Vec<&Fighter> = mine.filter(|f| !f.troop.is_siege()).collect();
        let near = |f: &&Fighter| {
            men.iter().any(|m| chebyshev(f.x as i16, f.y as i16, m.x as i16, m.y as i16) <= radius)
        };
        let foes: Vec<usize> = self.living_foes(unit).filter(near).map(cell).collect();
        self.can_walk_to(unit, &foes, 2 * radius as u16 + 1)
    }

    /// Some way, however long, leads to a man or engine of the unit that hit this one (`+0x0C`), by `foe_near`'s rules. `[I]` ours, C430: the original's
    /// player units answer no missile hit; the computer's in the field may march at the attacker (`UnitOrder_FieldFoot` `0x0048ACD2`), with no test for a way (`Order_OntoUnit` `0x0048C4BD`) `[V]`.
    pub(super) fn attacker_in_reach(&self, unit: usize) -> bool {
        let men = self.members(self.units.get(unit).last_attacker as usize);
        let foes: Vec<usize> = men.into_iter().map(|m| self.fighters[m].y as usize * DIM + self.fighters[m].x as usize).collect();
        self.can_walk_to(unit, &foes, u16::MAX)
    }

    fn can_walk_to(&self, unit: usize, foes: &[usize], most: u16) -> bool {
        if foes.is_empty() {
            return false;
        }
        let wall = if self.units.get(unit).side == SIDE_B { FLAG_WALL } else { 0 };
        let fires = self.members(unit).first().map_or(Vec::new(), |&m| self.fires_on_route(m));
        let cells = &self.field.cells;
        let steps = self.walk_to(foes, most, |to, from| {
            let shut = cells[to].flags & wall != 0 || fires.contains(&to) && !fires.contains(&from);
            let open = !shut || foes.contains(&to);
            !self.blocked[to] && open && levels_allow(cells[from].elevation, cells[to].elevation)
        });
        let men = self.members(unit).into_iter().map(|m| &self.fighters[m]);
        men.filter(|f| !f.troop.is_siege()).any(|f| steps[f.y as usize * DIM + f.x as usize] != 0)
    }
}
