use super::super::*;
use crate::figure::{Figure, State};
use crate::formation::WEAPON_CLASS;

/// The scan all three `Missile_FindTarget*` share (`0x004956CC`, `0x00495956`, `0x00495C41`): the
/// lowest score under `0xA0` among the enemies in a box of `range`, the first on a tie. A siege
/// engine scores +35 and is skipped by a man without a missile weapon; `weigh` rescores the rest. `[V]`
/// `ordered`, the shooter's `unit.orderedTarget`, scores as distance 0 (`00490000.c:2067`-`2093`). `[V]`
/// `[D]` the scan's own clear of a man whose owner is 0 (`:2068`-`2071`) is `aim_at_ordered`'s here.
pub(crate) fn best_target(
    figures: &[Figure],
    at: impl Fn(usize) -> Option<(u8, u8)>,
    shooter: usize,
    range: i32,
    restrict: usize,
    ordered: Option<usize>,
    weigh: impl Fn(&Figure, i32) -> i32,
) -> Option<usize> {
    let me = &figures[shooter];
    let melee_only = WEAPON_CLASS[me.troop.index()] == 0;
    let (sx, sy) = at(shooter)?;
    let mut best: Option<(i32, usize)> = None;
    for (i, f) in figures.iter().enumerate() {
        // Missile_FindTarget 0x004956CC: owner != 0, other owner, `state != 2` [V]
        if f.state == State::Dead || f.owner == me.owner || f.owner == 0 {
            continue;
        }
        if restrict != 0 && f.unit as usize != restrict || f.troop.is_siege() && melee_only {
            continue;
        }
        let Some((x, y)) = at(i) else { continue };
        let (dx, dy) = ((x as i32 - sx as i32).abs(), (y as i32 - sy as i32).abs());
        if dx > range || dy > range {
            continue;
        }
        let distance = if ordered == Some(i) { 0 } else { dx + dy };
        let score = if f.troop.is_siege() { distance + 35 } else { weigh(f, distance) };
        if score < 160 && best.is_none_or(|(b, _)| score < b) {
            best = Some((score, i));
        }
    }
    best.map(|(_, i)| i)
}

impl World<'_> {
    /// `Missile_FindTarget` (`0x004956CC`), reduced to what the order handlers
    /// need of it.
    pub(crate) fn find_missile_target(&self, shooter: usize, range: i32, restrict: usize) -> Option<usize> {
        self.best_target(shooter, range, restrict, |_, score| score)
    }

    /// [`best_target`] over the figures where the tick began.
    fn best_target(&self, shooter: usize, range: i32, restrict: usize, weigh: impl Fn(&Figure, i32) -> i32) -> Option<usize> {
        let ordered = self.units.ordered_by(self.figures[shooter].unit as usize);
        best_target(&self.figures[..], |i| self.positions.get(i).copied(), shooter, range, restrict, ordered, weigh)
    }

    pub(crate) fn to_cell(&mut self, cur: usize, cell: usize) {
        let (x, y) = ((cell % DIM) as i16, (cell / DIM) as i16);
        self.set_target(cur, x, y);
        self.ai.record(cur, Action::ToCell);
    }

    pub(crate) fn to_field_corner(&mut self, cur: usize, index: usize) {
        self.clear_withdrawing(cur);
        match self.field.layout {
            1 => {
                self.set_target(cur, 6, 74);
                self.ai.record(cur, Action::ToFieldCorner);
            }
            2 => {
                self.set_target(cur, 74, 74);
                self.ai.record(cur, Action::ToFieldCorner);
            }
            _ => self.to_castle_approach(cur, index),
        }
    }

    pub(crate) fn to_castle_approach(&mut self, cur: usize, index: usize) {
        self.clear_withdrawing(cur);
        let category = self.units.get(cur).category;
        let lane = self.ai.approach_lane & 3;
        let (x, y) = if category == 7 || self.field.orientation == 0 {
            self.field.castle_approach[index.min(5)][lane]
        } else if category == 1 {
            (self.field.castle_ref.0 + 10, self.field.castle_ref.1 + 10)
        } else {
            (self.field.castle_ref.0 + 2, self.field.castle_ref.1 + 15)
        };
        self.set_target(cur, x, y);
        self.ai.record(cur, Action::ToCastleApproach(index));
    }

    pub(crate) fn to_siege_staging(&mut self, cur: usize) {
        self.clear_withdrawing(cur);
        let lane = self.ai.approach_lane & 3;
        let (x, y) = if self.field.orientation == 0 {
            if self.ai.approach_score < 16 || self.ai.approach_score > 399 {
                self.field.castle_approach[0][lane]
            } else {
                let p = self.field.staging[lane];
                (p.0, p.1 + 5)
            }
        } else {
            (self.field.castle_ref.0 + 2, self.field.castle_ref.1 + 12)
        };
        self.set_target(cur, x, y);
        self.ai.record(cur, Action::ToSiegeStaging);
    }

    pub(crate) fn to_breach_or_staging(&mut self, cur: usize) {
        if self.ai.approach_score >= 401 {
            self.ai.record(cur, Action::DoNothing);
            return;
        }
        if self.ai.approach_score < 16 {
            let (sx, sy) = self.unit_pos(cur);
            for radius in 12..20 {
                if let Some((x, y)) = self.nearest_surface(sx as i32, sy as i32, radius, 2, false) {
                    self.set_target(cur, x as i16, y as i16);
                    self.ai.record(cur, Action::ToMoatCell);
                    return;
                }
            }
            self.ai.record(cur, Action::DoNothing);
            return;
        }
        let (x, y) = self.field.staging[self.ai.approach_lane & 3];
        self.set_target(cur, x, y);
        self.ai.record(cur, Action::ToSiegeStaging);
    }

    pub(crate) fn to_castle_objective(&mut self, cur: usize, mode: usize) {
        let cell = if mode == 1 || self.ai.ramparts_breached >= 1 || self.field.castle_index == 13 {
            self.field.castle_objective[0]
        } else {
            self.field.castle_objective[1]
        };
        self.to_cell(cur, cell);
        self.ai.record(cur, Action::ToCastleObjective(mode));
    }

    pub(crate) fn to_wall_slot(&mut self, cur: usize, group: usize, slot: usize) {
        self.clear_withdrawing(cur);
        let mut slot = slot % 16;
        let mut guard = 17;
        while guard > 0 {
            let (x, y) = self.field.wall_slot[group][slot];
            if x != 0 && y != 0 {
                break;
            }
            slot = (slot + 1) % 16;
            guard -= 1;
        }
        let (x, y) = self.field.wall_slot[group][slot];
        self.set_target(cur, x - 1, y - 2);
        self.ai.record(cur, Action::ToWallSlot(group, slot));
    }

    pub(crate) fn to_nearest_wall_cell(&mut self, cur: usize) {
        let (sx, sy) = self.unit_pos(cur);
        if let Some((x, y)) = self.find_cell_surface4(sx as i32, sy as i32, 40, 4) {
            self.set_target(cur, x as i16, y as i16);
            self.ai.record(cur, Action::ToNearestWallCell);
        } else {
            self.ai.record(cur, Action::DoNothing);
        }
    }

    pub(crate) fn to_wall_below_keep(&mut self, cur: usize) {
        let cell = self.field.castle_objective[0];
        let (x, y) = ((cell % DIM) as i32, (cell / DIM) as i32 + 4);
        if let Some((wx, wy)) = self.find_cell_surface4(x, y, 5, 4) {
            self.set_target(cur, wx as i16, wy as i16);
            self.ai.record(cur, Action::ToWallBelowKeep);
        } else {
            self.ai.record(cur, Action::DoNothing);
        }
    }

    pub(crate) fn to_surface5_near(&mut self, cur: usize, cell: usize) {
        let (x, y) = ((cell % DIM) as i32, (cell / DIM) as i32);
        if let Some((wx, wy)) = self.nearest_surface_from_box_corner(x, y, 5, 5) {
            self.set_target(cur, wx as i16, wy as i16);
            self.ai.record(cur, Action::ToSurface5Near);
        } else {
            self.ai.record(cur, Action::DoNothing);
        }
    }

    /// `Order_ToSecondTarget` (`0x0048B546`, `00480000.c:4584-4588`) orders the unit back to where
    /// it was raised. `[V]`
    pub(crate) fn to_second_target(&mut self, cur: usize) {
        self.clear_withdrawing(cur);
        let (x, y) = self.units.get(cur).start;
        self.set_target(cur, x, y);
        self.ai.record(cur, Action::ToSecondTarget);
    }

    /// `Missile_FindTargetPreferShooters` (`0x00495956`) and `Missile_FindTargetAvoidShooters`
    /// (`0x00495C41`) for one man, range `0x28`, any unit: a digger scores a quarter, a shooter half
    /// (`prefer`) or double (`!prefer`). `[V]` `unit.orderedTarget` is read (`00490000.c:2125`, `:2191`) and 0 here, `[I]`: every AI order
    /// calls `BattleUnit_Order` with no target, and only the UI (`00430000.c:7318`, `:7361`) and the
    /// network replay (`00440000.c:6069`) set one.
    pub(crate) fn weighted_target(&self, man: usize, prefer_shooters: bool) -> Option<usize> {
        self.best_target(man, 0x28, 0, |f, score| {
            if f.state == State::FillingMoat {
                score / 4
            } else if WEAPON_CLASS[f.troop.index()] != 0 {
                if prefer_shooters { score / 2 } else { score * 2 }
            } else {
                score
            }
        })
    }

    /// `Order_ToWallNearPreferredTarget` (`0x0048CBA9`, `00480000.c:5185-5206`) and
    /// `Order_ToWallNearAvoidedTarget` (`0x0048CCE3`): walk the unit's men in order and take the
    /// first whose target has a surface-4 cell within **20** (`0x14`, elevation 4) of it, `Siege_FindCellSurface4` (`0x00496566`). `[V]`
    pub(crate) fn to_wall_near_target(&mut self, cur: usize, prefer_shooters: bool) {
        let found = (0..self.figures.len())
            .filter(|&m| self.figures[m].owner != 0 && self.figures[m].unit as usize == cur)
            .find_map(|m| {
                let t = self.weighted_target(m, prefer_shooters)?;
                let (tx, ty) = self.positions[t];
                self.find_cell_surface4(tx as i32, ty as i32, 20, 4)
            });
        let action = if prefer_shooters {
            Action::ToWallNearPreferredTarget
        } else {
            Action::ToWallNearAvoidedTarget
        };
        if let Some((wx, wy)) = found {
            self.set_target(cur, wx as i16, wy as i16);
            self.ai.record(cur, action);
        } else {
            self.ai.record(cur, Action::DoNothing);
        }
    }

}
