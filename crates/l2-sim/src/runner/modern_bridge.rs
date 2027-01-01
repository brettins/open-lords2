//! Modern controls: a besieger's order at a raised drawbridge. `[I]` ours, C463.
//! `Cell_TryEnter` (`0x00490A44`, `00490000.c:287`) answers 0 for `0x40`, the raised drawbridge: a man never hits it, a ram does (`Cell_TryEnterEngineOrtho`
//! `0x00490FA2`, `:485`) `[V]`. The manual, p. 89: hacking the gate *"will not work on Drawbridges"*. In the original, and in Classic, men sent
//! there keep moving: one beside his own cell takes any free cell (`FUN_004904EC` `0x004904EC`, `00490000.c:106`), and each step clears `barred`
//! (`00480000.c:6582`), the count that would stop him `[V]`.

use super::modern_block::{edge, shape};
use super::modern_group::middle;
use super::*;
use crate::formation::SLOTS;
use crate::pathfind::levels_allow;
use crate::siege::FLAG_DRAWBRIDGE;

/// A click this near a raised bridge, on a cell the unit cannot walk to, is on its gatehouse. `[I]` ours, C463.
const GATEHOUSE: i32 = 3;

impl BattleRunner {
    /// Where each of `ids` goes for an order at the raised drawbridge; `None` for a unit that keeps the order as it is.
    /// Men form up beside the bridge, out of a ram's way; rams go to it. An order at the moat is one to fill it. `[I]` ours, C463.
    pub(super) fn bridge_dests(&self, ids: &[usize], at: (u8, u8)) -> Vec<Option<(u8, u8)>> {
        let water = self.dest_is_water((at.0 as i16, at.1 as i16));
        let Some(bridge) = self.raised_bridge_near(at).filter(|_| !water) else { return vec![None; ids.len()] };
        let foot: Vec<usize> = ids.iter().copied().filter(|&u| self.is_foot(u)).collect();
        ids.iter()
            .map(|&u| {
                let walk = self.besieger_walk(u)?;
                if walk[at.1 as usize * DIM + at.0 as usize] != 0 {
                    return None;
                }
                match foot.contains(&u) {
                    true => self.beside_bridge(&walk, &bridge, &foot),
                    false if self.is_ram_unit(u) => Some(ram_cell(at, &bridge)),
                    false => None,
                }
            })
            .collect()
    }

    /// A Modern unit of rams sent at a raised bridge: each goes at the one cell. `Formation_ComputeRect` (`0x0048A1C9`) gives two
    /// the cells 2 west and 1 east of the click, and a refused ram closer than 3 to its own stops for good (`00480000.c:6575`) `[V]`. `[I]` ours, C463.
    /// A unit that men were merged into is none, and keeps the order as it was.
    pub(crate) fn rams_at_bridge(&self, unit: usize) -> bool {
        let (x, y) = self.unit_dest(unit);
        self.is_modern(unit)
            && self.units.get(unit).side == SIDE_B
            && self.is_ram_unit(unit)
            && self.field.at(x as usize, y as usize).flags & FLAG_DRAWBRIDGE != 0
    }

    fn is_ram_unit(&self, unit: usize) -> bool {
        let members = self.members(unit);
        !members.is_empty() && members.iter().all(|&m| self.fighters[m].troop == Troop::BatteringRams)
    }

    /// The raised bridge's cells, when one is within [`GATEHOUSE`] of `at`.
    fn raised_bridge_near(&self, at: (u8, u8)) -> Option<Vec<(i32, i32)>> {
        let cells = self.field.cells.iter().enumerate().filter(|(_, c)| c.flags & FLAG_DRAWBRIDGE != 0);
        let bridge: Vec<(i32, i32)> = cells.map(|(c, _)| ((c % DIM) as i32, (c / DIM) as i32)).collect();
        let near = |&(x, y): &(i32, i32)| chebyshev(x as i16, y as i16, at.0 as i16, at.1 as i16) as i32 <= GATEHOUSE;
        (self.siege.is_siege && bridge.iter().any(near)).then_some(bridge)
    }

    /// Non-zero on every cell the besieging unit's first man can walk to, or hack his way to through a wall.
    fn besieger_walk(&self, unit: usize) -> Option<Vec<u16>> {
        let first = self.members(unit).first().map(|&m| &self.fighters[m])?;
        let level = |c: usize| self.field.cells[c].elevation;
        (self.units.get(unit).side == SIDE_B).then(|| {
            self.walk_to(&[first.y as usize * DIM + first.x as usize], u16::MAX, |cur, n| {
                !self.blocked[n] && levels_allow(level(cur), level(n))
            })
        })
    }

    /// Left, top, columns and rows of the rectangle `reform_unit` makes of `foot` sent to `(x, y)`.
    fn foot_rect(&self, foot: &[usize], men: usize, (x, y): (i32, i32)) -> (i32, i32, i32, i32) {
        if let [only] = *foot {
            let (footprint, cols) = self.unit_geometry(only, &self.members(only));
            let rect = formation::compute_rect((x as i16, y as i16), men, footprint, cols);
            return (rect.origin_x, rect.origin_y, rect.cols, rect.rows(men));
        }
        let (wide, deep) = shape(men.max(1), self.in_column(foot));
        (edge(x, wide), edge(y, deep), wide, deep)
    }

    /// Marks the rectangles of comrades ordered somewhere whose men are not yet sent there (`reform_gate`), as in orders given while paused.
    fn take_ordered_places(&self, foot: &[usize], taken: &mut [bool]) {
        let Some(owner) = foot.first().map(|&u| self.units.get(u).owner) else { return };
        let waits = |&u: &usize| {
            let s = self.units.get(u);
            s.is_live() && s.owner == owner && s.reform_gate && !foot.contains(&u) && self.is_foot(u)
        };
        let waiting: Vec<usize> = (1..=MAX_UNITS).filter(waits).collect();
        for &u in &waiting {
            let dest = self.unit_dest(u);
            let with: Vec<usize> = waiting.iter().copied().filter(|&o| self.unit_dest(o) == dest).collect();
            let men = with.iter().map(|&o| self.members(o).len()).sum();
            let (ox, oy, wide, deep) = self.foot_rect(&with, men, (dest.0 as i32, dest.1 as i32));
            for (x, y) in (oy..oy + deep).flat_map(|y| (ox..ox + wide).map(move |x| (x, y))) {
                if SLOTS.contains(&x) && SLOTS.contains(&y) {
                    taken[y as usize * DIM + x as usize] = true;
                }
            }
        }
    }

    /// The cell whose rectangle is open, free of comrades who stay, clear of the bridge's columns and one more each side, with its middle
    /// nearest the bridge; the side the men come from breaks near ties. With no such room, the best cell they can walk to by the same measure.
    fn beside_bridge(&self, walk: &[u16], bridge: &[(i32, i32)], foot: &[usize]) -> Option<(u8, u8)> {
        let (west, east) = (bridge.iter().map(|b| b.0).min()? - 1, bridge.iter().map(|b| b.0).max()? + 1);
        let members: Vec<usize> = foot.iter().flat_map(|&u| self.members(u)).collect();
        let from = middle(members.iter().map(|&m| &self.fighters[m]));
        let mut taken = self.taken_by_others(foot);
        self.take_ordered_places(foot, &mut taken);
        let open = |x: i32, y: i32| {
            let c = y as usize * DIM + x as usize;
            walk[c] != 0 && self.field.cells[c].flags & crate::siege::FLAG_WALL == 0
        };
        let rect = |at: (i32, i32)| self.foot_rect(foot, members.len(), at);
        let room = |at: (i32, i32)| {
            let (ox, oy, wide, deep) = rect(at);
            let free = |x: i32, y: i32| SLOTS.contains(&x) && SLOTS.contains(&y) && open(x, y) && !taken[y as usize * DIM + x as usize];
            (ox > east || ox + wide - 1 < west) && (oy..oy + deep).all(|y| (ox..ox + wide).all(|x| free(x, y)))
        };
        // In half cells, so that both sides of the bridge measure the same.
        let apart = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs() + (a.1 - b.1).abs();
        let gate = (west + east, 2 * bridge[0].1);
        let far = |&&at: &&(i32, i32)| {
            let (ox, oy, wide, deep) = rect(at);
            let centre = (2 * ox + wide - 1, 2 * oy + deep - 1);
            (8 * apart(centre, gate) + apart(centre, (2 * from.0, 2 * from.1)), at.1, at.0)
        };
        let cells: Vec<(i32, i32)> = SLOTS.flat_map(|y| SLOTS.map(move |x| (x, y))).filter(|&(x, y)| open(x, y)).collect();
        let roomy = cells.iter().filter(|&&at| room(at)).min_by_key(far);
        let best = roomy.or_else(|| cells.iter().min_by_key(far));
        best.map(|&(x, y)| (x as u8, y as u8))
    }
}

/// The bridge cell nearest `at` with bridge on both sides of it: a ram three cells wide meets no gatepost there.
fn ram_cell(at: (u8, u8), bridge: &[(i32, i32)]) -> (u8, u8) {
    let inner = |b: &&(i32, i32)| bridge.contains(&(b.0 - 1, b.1)) && bridge.contains(&(b.0 + 1, b.1));
    let far = |b: &&(i32, i32)| ((b.0 - at.0 as i32).pow(2) + (b.1 - at.1 as i32).pow(2), b.1, b.0);
    let best = bridge.iter().filter(inner).min_by_key(far).or_else(|| bridge.iter().min_by_key(far));
    best.map_or(at, |b| (b.0 as u8, b.1 as u8))
}
