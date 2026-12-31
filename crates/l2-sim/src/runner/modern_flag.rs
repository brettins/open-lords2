//! Modern controls, a besieger's order at the castle (#442) and at the keep's flag (#239). `[I]` ours, C272: the original
//! has one scheme, and Classic keeps what it does. There the flag's cell is offered once an order
//! and, when `BattleUnit_NeedsReform` (`0x00489654`) passes, once every 500 frames (`reTarg`,
//! `Battle_UpdateAllUnits` `0x00489401`), to the unit's nearest man by `Dist_Manhattan`, fighting
//! or not (`Formation_NearestFreeFigure` `0x00489A62` skips state 2 alone), and a man in a fight
//! takes one step toward the flag and loses that destination if an enemy is still beside him [V] (#492).

use super::*;
use crate::Resume;

/// Frames between two looks. `[I]` ours.
pub(crate) const FLAG_LOOK: u32 = 16;

impl BattleRunner {
    /// Every [`FLAG_LOOK`] frames each Modern besieging unit ordered at the flag's cell sends it
    /// the man with the shortest walk there who can walk, as a reform sends him
    /// (`Formation_SendFigure` `0x00489B8D`): alive, not an engine, idle, or, with no enemy beside him, chasing, in a duel
    /// or done with a chase (C352). Sent from beside an enemy, he would walk out of the fight (#492). `is_modern` as in `engages`; no unit of a realm that
    /// plays Modern is the computer's today, so no test holds that term.
    pub(crate) fn keep_men_on_the_flag(&mut self) {
        if !self.siege.is_siege || self.tick % FLAG_LOOK != 0 {
            return;
        }
        let mut walked: Option<(usize, Vec<u16>)> = None;
        for unit in 1..=MAX_UNITS {
            let u = *self.units.get(unit);
            if !u.is_live() || u.side != SIDE_B || !self.is_modern(unit) {
                continue;
            }
            let (x, y) = self.unit_dest(unit);
            let flag = y as usize * DIM + x as usize;
            if self.field.cells[flag].flags & crate::siege::FLAG_KEEP == 0 {
                continue;
            }
            if walked.as_ref().is_none_or(|w| w.0 != flag) {
                walked = Some((flag, self.walk_from(flag)));
            }
            let walk = &walked.as_ref().expect("set above").1;
            let nearest = self
                .members(unit)
                .into_iter()
                .filter(|&m| {
                    let f = &self.fighters[m];
                    let state = self.sim.figures[f.sim].state;
                    !f.troop.is_siege()
                        && self.is_alive(m)
                        && (matches!(state, State::Idle | State::AttackingWall(Resume::Idle | Resume::Chasing))
                            || matches!(state, State::Melee | State::Chasing | State::Standing)
                                && self.adjacent_enemy(m, true).is_none()
                                && !self.touches_opponent(m))
                })
                .filter_map(|m| {
                    let f = &self.fighters[m];
                    let steps = walk[f.y as usize * DIM + f.x as usize];
                    (steps != 0).then_some((steps, m))
                })
                .min();
            if let Some((_, m)) = nearest {
                let state = self.sim.figures[self.fighters[m].sim].state;
                // [D] ours: a man at a wall on his way to the flag (state 6) is not sent again: an order would end the state and cost him the next hit
                let on_his_way = matches!(state, State::Idle | State::AttackingWall(Resume::Idle));
                if self.fighters[m].target != (x as u8, y as u8) || !on_his_way {
                    self.send_figure(unit, m, x as i32, y as i32, false);
                }
            }
        }
    }

    /// His opponent is on one of the eight cells beside him, at any height: `Cell_TryEnter` (`0x00490A44`) starts a
    /// duel one level up or down, where [`Self::adjacent_enemy`] sees nobody. `[I]` ours, #498.
    fn touches_opponent(&self, i: usize) -> bool {
        self.opponent_of(i).filter(|&o| self.is_alive(o)).is_some_and(|o| {
            let (a, b) = (&self.fighters[i], &self.fighters[o]);
            chebyshev(a.x as i16, a.y as i16, b.x as i16, b.y as i16) < 2
        })
    }

    /// A cell of the castle a besieger can be sent at: standing wall, rampart, raised drawbridge or keep. `[I]` ours, #442.
    pub(super) fn is_castle(&self, x: usize, y: usize) -> bool {
        use crate::siege::{FLAG_DRAWBRIDGE, FLAG_KEEP, FLAG_WALL, SURFACE_KEEP, SURFACE_RAMPART_WALK};
        let c = self.field.at(x, y);
        self.siege.is_siege
            && (c.flags & (FLAG_DRAWBRIDGE | FLAG_KEEP | FLAG_WALL) != 0
                || matches!(c.surface, SURFACE_KEEP | SURFACE_RAMPART_WALK))
    }

    /// The unit was ordered to attack the castle, not to move past it. `[I]` ours, C272, #442. `[V]` for men the
    /// original has one order for both (`Battle_OrderSelection` `0x0043C634`, `BattleUnit_Order` `0x00479E90`).
    pub(crate) fn attacks_castle(&self, unit: usize) -> bool {
        let (x, y) = self.unit_dest(unit);
        self.units.get(unit).side == SIDE_B && self.is_castle(x as usize, y as usize)
    }

    /// A Modern man at a wall that was only in his way turns to an enemy beside him, man or engine. State 6
    /// (`BattleMan_StateAttackWall` `0x00483A88`) looks for none, and Classic keeps that. `[I]` ours, #442.
    pub(crate) fn leaves_wall_to_fight(&self, i: usize) -> bool {
        let unit = self.unit_of(i);
        self.is_modern(unit) && !self.attacks_castle(unit) && self.adjacent_enemy(i, true).is_some()
    }

    /// The unit was ordered to attack the castle and one of its men is at a wall. `[I]` ours, #442.
    pub(super) fn is_at_the_castle(&self, unit: usize) -> bool {
        self.attacks_castle(unit)
            && self.members(unit).iter().any(|&m| {
                matches!(self.sim.figures[self.fighters[m].sim].state, State::AttackingWall(_))
            })
    }

    /// Steps to `from` for every cell a man can walk from, 0 where he cannot: the path map
    /// (`0x10`, `0x40`) and the level rule of `Cell_TryEnter` (`0x00490A44`), figures and engines' marks
    /// left out. `from` itself is 1.
    fn walk_from(&self, from: usize) -> Vec<u16> {
        let level = |c: usize| self.field.cells[c].elevation as i32;
        self.walk_to(&[from], u16::MAX, |cur, n| crate::movement::can_step_elevation(level(n), level(cur)))
    }

    /// 1 on each of `to`, and one more a step on every cell of the path map (`blocked`) a man walks to one of them from, up
    /// to `most`; 0 elsewhere. `may_step(to, from)` is one step of that walk. `[I]` ours, C430: [`Self::walk_from`] and `foe_near`.
    pub(super) fn walk_to(&self, to: &[usize], most: u16, may_step: impl Fn(usize, usize) -> bool) -> Vec<u16> {
        let mut steps = vec![0u16; self.field.cells.len()];
        let mut queue: std::collections::VecDeque<usize> = to.iter().copied().collect();
        for &c in to {
            steps[c] = 1;
        }
        while let Some(cur) = queue.pop_front().filter(|&c| steps[c] < most) {
            let (cx, cy) = ((cur % DIM) as i32, (cur / DIM) as i32);
            for (dx, dy) in FACING_DELTA {
                let (nx, ny) = (cx + dx, cy + dy);
                if !(0..DIM as i32).contains(&nx) || !(0..DIM as i32).contains(&ny) {
                    continue;
                }
                let n = ny as usize * DIM + nx as usize;
                if steps[n] != 0 || self.blocked[n] || !may_step(cur, n) {
                    continue;
                }
                steps[n] = steps[cur] + 1;
                queue.push_back(n);
            }
        }
        steps
    }
}
