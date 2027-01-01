//! Modern controls: a garrison stays in its castle. `[I]` ours, C458.

use super::*;
use crate::siege::SURFACE_RAMPART_WALK;

fn at<T: Into<i32>>(x: T, y: T) -> usize {
    (y.into() * DIM as i32 + x.into()) as usize
}

fn far(a: (i32, i32), b: (i32, i32)) -> i32 {
    chebyshev(a.0 as i16, a.1 as i16, b.0 as i16, b.1 as i16)
}

impl BattleRunner {
    /// Surface 4 and up, the line `Formation_SlotIsUsable` (`0x0048A672`) draws for a garrison's empty cells `[V]`. In
    /// `stnfield.pl8` every cell a besieger reaches with the gates shut is below it, at all five levels `[V]`.
    pub(crate) fn in_castle(&self, cell: usize) -> bool {
        self.field.cells[cell].surface >= SURFACE_RAMPART_WALK
    }

    fn is_modern_garrison(&self, unit: usize) -> bool {
        self.siege.is_siege && self.is_modern(unit) && self.units.get(unit).side == SIDE_A
    }

    /// `[I]` ours, C458.
    fn is_kept_in(&self, unit: usize) -> bool {
        if !self.is_modern_garrison(unit) {
            return false;
        }
        let men = self.members(unit);
        let within = men.iter().filter(|&&m| self.in_castle(at(self.fighters[m].x, self.fighters[m].y)));
        2 * within.count() > men.len()
    }

    /// `[I]` ours, C458.
    pub(super) fn may_stand(&self, unit: usize, x: i32, y: i32) -> bool {
        self.in_castle(at(x, y)) || !self.is_kept_in(unit)
    }

    /// A unit that is kept in and sent to a place inside gives no man a place outside. `[I]` ours, C458:
    /// `Formation_RectIsClear` (`0x00489F9D`) reads no surface but the destination's, and `Formation_SlotIsUsable` (`0x0048A672`)
    /// takes an enemy's cell anywhere `[V]`.
    pub(super) fn places_kept_in(&self, unit: usize, dest: (i16, i16)) -> bool {
        self.in_castle(at(dest.0, dest.1)) && self.is_kept_in(unit)
    }

    /// A Modern garrison's man inside the castle and sent to a place inside takes no route outside it. `[I]` ours, C458:
    /// `Path_BuildBlockedMap` (`0x00471F45`) shuts the cells comrades stand on, and the only route left can be through the gate `[V]`.
    pub(crate) fn keeps_to_castle(&self, i: usize) -> bool {
        let f = &self.fighters[i];
        self.is_modern_garrison(self.unit_of(i)) && self.in_castle(at(f.x, f.y)) && self.in_castle(at(f.target.0, f.target.1))
    }

    /// `[I]` ours, C458.
    pub(crate) fn leaves_castle(&self, i: usize, cell: usize) -> bool {
        !self.in_castle(cell) && self.keeps_to_castle(i)
    }

    /// `dest`, or when `unit` may not stand there the cell fewest steps away, by a way inside the castle, that is as near
    /// `enemy` as `Order_StopShortOfTarget` (`0x00497437`) brings bows; with none, the man inside who is nearest the unit's
    /// middle. `[I]` ours, C458: `BattleUnit_Order` (`0x00479E90`) sends a garrison's bows out to the pulled-back cell `[V]`.
    pub(super) fn place_inside(&self, unit: usize, dest: (i32, i32), enemy: (i32, i32)) -> (i32, i32) {
        if self.may_stand(unit, dest.0, dest.1) {
            return dest;
        }
        let keep = self.unit_missile_range(unit).unwrap_or(0) - stop_short::STOP_SHORT;
        let u = self.units.get(unit);
        let Some(middle) = self.man_inside(&[unit], (u.x as i32, u.y as i32)) else { return dest };
        let cells = self.walkable_within((middle.0 as i16, middle.1 as i16), |x, y| self.in_castle(at(x, y)));
        let burns = |&(x, y): &(i32, i32)| crate::fire::burns_men(self.field.at(x as usize, y as usize).surface);
        cells.into_iter().find(|c| far(*c, enemy) <= keep && !burns(c)).unwrap_or(middle)
    }

    /// The cell of the man of `units` inside who is nearest `to`. `[I]` ours, C458.
    fn man_inside(&self, units: &[usize], to: (i32, i32)) -> Option<(i32, i32)> {
        let men = units.iter().flat_map(|&u| self.members(u)).map(|m| (self.fighters[m].x as i32, self.fighters[m].y as i32));
        men.filter(|&(x, y)| self.in_castle(at(x, y))).min_by_key(|&m| far(m, to))
    }

    /// `cell`, or for an order with a garrison's unit in it, at a castle cell no man can stand on, the nearest cell inside that
    /// its man nearest the click can walk to. `[I]` ours, C458: `nearest_open` can answer with field. `BattleUnit_Order` (`0x00479E90`) keeps the
    /// clicked cell and `Formation_SlotIsUsable` (`0x0048A672`) looks for places round it `[V]`. An order at a hut is C442's.
    pub(super) fn inside_the_wall(&self, units: &[usize], cell: (u8, u8)) -> (u8, u8) {
        let (to, c) = ((cell.0 as i32, cell.1 as i32), at(cell.0, cell.1));
        let in_units: Vec<usize> = units.iter().copied().filter(|&u| self.is_kept_in(u)).collect();
        if !self.in_castle(c) || !self.field.cells[c].impassable() || self.is_hut(c) {
            return cell;
        }
        let Some(from) = self.man_inside(&in_units, to) else { return cell };
        let cells = self.walkable_within((from.0 as i16, from.1 as i16), |x, y| self.in_castle(at(x, y)));
        let near = |&(x, y): &(i32, i32)| ((x - to.0).pow(2) + (y - to.1).pow(2), y, x);
        cells.into_iter().filter(|&(x, y)| self.may_be_given(x, y)).min_by_key(near).map_or(cell, |(x, y)| (x as u8, y as u8))
    }

    /// Where a unit told to stop or to turn stands: `place`, or for a unit that is kept in the man of its `block` inside nearest it. `[I]` ours, C458:
    /// the middle of its men, or of its block, can be outside where the wall bends in.
    pub(super) fn stop_inside(&self, unit: usize, block: &[usize], place: (i16, i16)) -> (i16, i16) {
        let to = (place.0 as i32, place.1 as i32);
        if self.may_stand(unit, to.0, to.1) {
            return place;
        }
        self.man_inside(block, to).map_or(place, |(x, y)| (x as i16, y as i16))
    }
}
