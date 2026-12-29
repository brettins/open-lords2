//! Modern controls, B340 fixed: a unit's men attacking a siege engine. `[I]` ours, C354, C376.

use super::*;
use crate::figure::Figure;

impl BattleRunner {
    pub(super) fn fights_an_engine(&self, m: usize) -> bool {
        !self.ai.quirks.reproduces(Quirk::EnginesCannotBeReached)
            && self.sim.figures[self.fighters[m].sim].state == State::Melee
            && self.opponent_of(m).is_some_and(|o| fire::is_engine(self.fighters[o].troop))
    }

    /// `unit`'s men attacking a siege engine, as they are, for [`Self::carry_on`] after an order the player did not give.
    /// `[I]` ours, C376.
    pub(crate) fn men_at_engines(&self, unit: usize) -> Vec<(usize, Fighter, Figure)> {
        let men = self.members(unit).into_iter().filter(|&m| self.fights_an_engine(m));
        men.map(|m| (m, self.fighters[m].clone(), self.sim.figures[self.fighters[m].sim])).collect()
    }

    pub(crate) fn carry_on(&mut self, men: Vec<(usize, Fighter, Figure)>) {
        for (m, fighter, figure) in men {
            self.sim.figures[fighter.sim] = figure;
            self.fighters[m] = fighter;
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
