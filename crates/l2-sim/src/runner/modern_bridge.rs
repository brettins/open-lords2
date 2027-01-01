//! Modern controls: a besieger's order at a raised drawbridge. `[I]` ours, C463.
//! `Cell_TryEnter` (`0x00490A44`, `00490000.c:287`) answers 0 for `0x40`, the raised drawbridge: a man never hits it, a ram does (`Cell_TryEnterEngineOrtho`
//! `0x00490FA2`, `:485`) `[V]`. The manual, p. 89: hacking the gate *"will not work on Drawbridges"*. In the original, and in Classic, men sent
//! there side-step below it for good: `FUN_004904EC` (`0x004904EC`) finds a free cell each time, and a step clears `barred` (`00480000.c:6582`) `[V]`.

use super::modern_block::{edge, shape};
use super::*;
use crate::formation::SLOTS;
use crate::pathfind::levels_allow;
use crate::siege::FLAG_DRAWBRIDGE;

/// A click this near a raised bridge, on a cell the unit cannot walk to, is on its gatehouse. `[I]` ours, C463.
const GATEHOUSE: i32 = 3;

impl BattleRunner {
    /// Where each of `ids` goes for an order at the raised drawbridge; `None` for a unit that keeps the order as it is.
    /// Men form up beside the bridge, out of a ram's way; rams go to it. `[I]` ours, C463.
    pub(super) fn bridge_dests(&self, ids: &[usize], at: (u8, u8)) -> Vec<Option<(u8, u8)>> {
        let Some(bridge) = self.raised_bridge_near(at) else { return vec![None; ids.len()] };
        let foot: Vec<usize> = ids.iter().copied().filter(|&u| self.is_foot(u)).collect();
        let size = self.foot_rect(&foot);
        let from = mean(foot.iter().flat_map(|&u| self.members(u)).map(|m| (self.fighters[m].x as i32, self.fighters[m].y as i32)));
        ids.iter()
            .map(|&u| {
                let walk = self.besieger_walk(u)?;
                if walk[at.1 as usize * DIM + at.0 as usize] != 0 {
                    return None;
                }
                match foot.contains(&u) {
                    true => self.beside_bridge(&walk, &bridge, size, from),
                    false if self.is_ram_unit(u) => Some(ram_cell(at, &bridge)),
                    false => None,
                }
            })
            .collect()
    }

    /// A Modern unit of rams sent at a raised bridge: each goes at the one cell. `Formation_ComputeRect` (`0x0048A1C9`) sends two to the
    /// bridge's ends, where the first gives up within 3 cells of its own (`00480000.c:6574`) and blocks the other `[V]`. `[I]` ours, C463.
    pub(crate) fn rams_at_bridge(&self, unit: usize) -> bool {
        let (x, y) = self.unit_dest(unit);
        self.is_modern(unit)
            && self.units.get(unit).side == SIDE_B
            && self.is_ram_unit(unit)
            && self.field.at(x as usize, y as usize).flags & FLAG_DRAWBRIDGE != 0
    }

    fn is_ram_unit(&self, unit: usize) -> bool {
        self.members(unit).first().is_some_and(|&m| self.fighters[m].troop == Troop::BatteringRams)
    }

    /// The raised bridge's cells, when one is within [`GATEHOUSE`] of `at`.
    fn raised_bridge_near(&self, at: (u8, u8)) -> Option<Vec<(i32, i32)>> {
        let cells = self.field.cells.iter().enumerate().filter(|(_, c)| c.flags & FLAG_DRAWBRIDGE != 0);
        let bridge: Vec<(i32, i32)> = cells.map(|(c, _)| ((c % DIM) as i32, (c / DIM) as i32)).collect();
        let near = |&(x, y): &(i32, i32)| (x - at.0 as i32).abs().max((y - at.1 as i32).abs()) <= GATEHOUSE;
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

    /// Columns and rows `reform_unit` gives these units.
    fn foot_rect(&self, foot: &[usize]) -> (i32, i32) {
        let men: usize = foot.iter().map(|&u| self.members(u).len()).sum();
        match *foot {
            [only] => {
                let cols = self.unit_geometry(only, &self.members(only)).1.clamp(1, men.max(1) as i32);
                (cols, (men as i32 + cols - 1) / cols)
            }
            _ => shape(men.max(1), self.in_column(foot)),
        }
    }

    /// The cell whose rectangle is open, clear of the bridge's columns and one more each side, with its middle nearest the bridge; the side
    /// the men come `from` breaks near ties. With no such room, the best cell they can walk to by the same measure.
    fn beside_bridge(
        &self,
        walk: &[u16],
        bridge: &[(i32, i32)],
        (wide, deep): (i32, i32),
        from: (i32, i32),
    ) -> Option<(u8, u8)> {
        let (west, east) = (bridge.iter().map(|b| b.0).min()? - 1, bridge.iter().map(|b| b.0).max()? + 1);
        let open = |x: i32, y: i32| {
            let c = y as usize * DIM + x as usize;
            walk[c] != 0 && self.field.cells[c].flags & crate::siege::FLAG_WALL == 0
        };
        let room = |x: i32, y: i32| {
            let (ox, oy) = (edge(x, wide), edge(y, deep));
            (ox > east || ox + wide - 1 < west) && (oy..oy + deep).all(|y| (ox..ox + wide).all(|x| open(x, y)))
        };
        // In half cells, so that both sides of the bridge measure the same.
        let apart = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs() + (a.1 - b.1).abs();
        let gate = (west + east, 2 * bridge[0].1);
        let far = |&&(x, y): &&(i32, i32)| {
            let middle = (2 * edge(x, wide) + wide - 1, 2 * edge(y, deep) + deep - 1);
            (8 * apart(middle, gate) + apart(middle, (2 * from.0, 2 * from.1)), y, x)
        };
        let cells: Vec<(i32, i32)> = SLOTS.flat_map(|y| SLOTS.map(move |x| (x, y))).filter(|&(x, y)| open(x, y)).collect();
        let roomy = cells.iter().filter(|&&(x, y)| room(x, y)).min_by_key(far);
        let best = roomy.or_else(|| cells.iter().min_by_key(far));
        best.map(|&(x, y)| (x as u8, y as u8))
    }
}

fn mean(cells: impl Iterator<Item = (i32, i32)>) -> (i32, i32) {
    let (n, x, y) = cells.fold((0, 0, 0), |s, c| (s.0 + 1, s.1 + c.0, s.2 + c.1));
    (x / n.max(1), y / n.max(1))
}

/// The bridge cell nearest `at` with bridge on both sides of it: a ram three cells wide meets no gatepost there.
fn ram_cell(at: (u8, u8), bridge: &[(i32, i32)]) -> (u8, u8) {
    let inner = |b: &&(i32, i32)| bridge.contains(&(b.0 - 1, b.1)) && bridge.contains(&(b.0 + 1, b.1));
    let far = |b: &&(i32, i32)| ((b.0 - at.0 as i32).pow(2) + (b.1 - at.1 as i32).pow(2), b.1, b.0);
    let best = bridge.iter().filter(inner).min_by_key(far).or_else(|| bridge.iter().min_by_key(far));
    best.map_or(at, |b| (b.0 as u8, b.1 as u8))
}
