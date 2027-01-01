//! Modern controls, B340 fixed: a unit's men attacking a siege engine. `[I]` ours, C354, C376.

use super::*;
use crate::figure::Figure;

impl BattleRunner {
    pub(super) fn fights_an_engine(&self, m: usize) -> bool {
        !self.ai.quirks.reproduces(Quirk::EnginesCannotBeReached)
            && self.sim.figures[self.fighters[m].sim].state == State::Melee
            && self.opponent_of(m).is_some_and(|o| fire::is_engine(self.fighters[o].troop))
    }

    /// `[I]` ours, C379: state 8 (`0x004831D8`, `00480000.c:1401`) would send him at an enemy at any distance (`chase_target`); he
    /// goes back to his unit ([`Self::rejoin`]). Not in a charge (`halted`), nor from an engine that is only re-formed.
    pub(crate) fn destroyed_an_engine(&self, i: usize) -> bool {
        let unit = self.unit_of(i);
        !self.ai.quirks.reproduces(Quirk::EnginesCannotBeReached)
            && self.is_modern(unit)
            && !self.units.get(unit).halted
            && self.opponent_of(i).is_some_and(|o| fire::is_engine(self.fighters[o].troop) && !self.is_alive(o))
    }

    /// `unit`'s men attacking a siege engine, as they are, for [`Self::carry_on`] after an order the player did not give.
    /// `[I]` ours, C376.
    pub(crate) fn men_at_engines(&self, unit: usize) -> Vec<(usize, Figure)> {
        self.men_as_they_are(unit, |m| self.fights_an_engine(m))
    }

    /// `[I]` ours, C441: a bowman struck by an enemy (state 4) stays in the fight: `Order_ShootAtUnit` (`0x0048C974`,
    /// `00480000.c:5136-5146`) would set him to state 17, and its callers do not give it while `inMelee` is set
    /// (`UnitOrder_FieldMissile` `0x0048A9D2`) `[V]`.
    pub(crate) fn men_fighting(&self, unit: usize) -> Vec<(usize, Figure)> {
        self.men_as_they_are(unit, |m| self.sim.figures[self.fighters[m].sim].state == State::Melee)
    }

    fn men_as_they_are(&self, unit: usize, which: impl Fn(usize) -> bool) -> Vec<(usize, Figure)> {
        let men = self.members(unit).into_iter().filter(|&m| which(m));
        men.map(|m| (self.fighters[m].sim, self.sim.figures[self.fighters[m].sim])).collect()
    }

    pub(crate) fn carry_on(&mut self, men: Vec<(usize, Figure)>) {
        for (sim, figure) in men {
            self.sim.figures[sim] = figure;
        }
    }

    /// [D] ours, C354, B340 fixed: `Order_ChargeNearest` (`0x0048C8AF`) never picks an engine and would take men off the one they are fighting.
    pub(super) fn fights_engines_alone(&self, unit: usize) -> bool {
        !self.ai.quirks.reproduces(Quirk::EnginesCannotBeReached)
            && self.members(unit).into_iter().all(|m| {
                self.sim.figures[self.fighters[m].sim].state != State::Melee || self.fights_an_engine(m)
            })
    }
}
