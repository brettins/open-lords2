//! Modern controls: where one order sends each of the chosen units. `[I]` ours, C437; the block they form is `modern_block.rs`.

use super::modern_block::{edge, shape};
use super::*;
use crate::formation::SLOTS;

/// Units farther than this from the middle of the selection stop, hold and turn where they are. `[I]` ours, C437.
pub(super) const GATHER: i32 = 8;

/// The mean of the men's cells.
pub(super) fn middle<'a>(men: impl Iterator<Item = &'a Fighter>) -> (i32, i32) {
    let (n, x, y) = men.fold((0, 0, 0), |s, f| (s.0 + 1, s.1 + f.x as i32, s.2 + f.y as i32));
    (x / n.max(1), y / n.max(1))
}

impl BattleRunner {
    /// One order's place for each of `ids`. Men are sent to `at` itself, where they form one block; siege engines, three
    /// cells wide (`FOOTPRINT`), line up on the side they come from, or the other side where the map has no room. All go to `at` when an enemy is pointed at (B340, C354:
    /// a man may walk up to an engine), when it is the castle for the besieger (`Cell_TryEnter` `0x00490A44`: one man's
    /// step at the keep's cell wins `[V]`, #239, #442), a hut he is to burn (`is_hut`, C442) or the moat. `[I]` ours, C437.
    pub(super) fn group_dests(&self, ids: &[usize], at: (u8, u8), target: Option<usize>) -> Vec<(u8, u8)> {
        let mut dests = vec![at; ids.len()];
        let castle = ids.first().is_some_and(|&u| self.units.get(u).side == SIDE_B)
            && (self.is_castle(at.0 as usize, at.1 as usize) || self.is_hut(at.1 as usize * DIM + at.0 as usize));
        let water = self.dest_is_water((at.0 as i16, at.1 as i16));
        if ids.len() < 2 || target.is_some() || castle || water {
            return dests;
        }
        let engines: Vec<usize> = (0..ids.len()).filter(|&k| !self.is_foot(ids[k])).collect();
        let foot: Vec<usize> = ids.iter().copied().filter(|&u| self.is_foot(u)).collect();
        let men: usize = foot.iter().map(|&u| self.members(u).len()).sum();
        let (wide, deep) = if men == 0 { (0, 0) } else { shape(men, self.in_column(&foot)) };
        // [I] ours, C437: rows of engine units, each no wider than the block or 18 cells, whichever is more; each `(k, x from the row's left)`.
        let mut rows: Vec<(i32, i32, Vec<(usize, i32)>)> = Vec::new();
        for &k in &engines {
            let (w, h, _) = self.engine_rect(ids[k]);
            match rows.last_mut() {
                Some(r) if r.0 + w <= wide.max(18) => {
                    r.2.push((k, r.0));
                    (r.0, r.1) = (r.0 + w, r.1.max(h));
                }
                _ => rows.push((w, h, vec![(k, 0)])),
            }
        }
        let height: i32 = rows.iter().map(|r| r.1).sum();
        let from_below = engines.iter().map(|&k| self.units.get(ids[k]).y as i32 - at.1 as i32).sum::<i32>() >= 0;
        let top = edge(at.1 as i32, deep);
        let (above, below) = (top - height >= *SLOTS.start(), top + deep + height - 1 <= *SLOTS.end());
        let mut y = match men {
            0 => edge(at.1 as i32, height),
            _ if below && (from_below || !above) => top + deep,
            _ => top - height,
        };
        for (width, h, units) in rows {
            let left = edge(at.0 as i32, width);
            for (k, dx) in units {
                // An engine stands in the middle of its cells.
                let (_, _, off) = self.engine_rect(ids[k]);
                let clamp = |v: i32| v.clamp(*SLOTS.start(), *SLOTS.end()) as u8;
                dests[k] = (clamp(left + dx + 1 + off.0), clamp(y + 1 + off.1));
            }
            y += h;
        }
        dests
    }

    /// Width and height of an engine unit, and how far its destination is from its first engine (`Formation_ComputeRect`
    /// `0x0048A1C9`).
    fn engine_rect(&self, unit: usize) -> (i32, i32, (i32, i32)) {
        let members = self.members(unit);
        let (footprint, cols) = self.unit_geometry(unit, &members);
        let mid = DIM as i16 / 2;
        let rect = formation::compute_rect((mid, mid), members.len(), footprint, cols);
        let rows = rect.rows(members.len());
        (rect.cols * footprint, rows * footprint, (mid as i32 - rect.origin_x, mid as i32 - rect.origin_y))
    }

    /// Where `unit` is to form up after `verb`, when that is not round its own middle. A block at rest that is told to stop or
    /// hold keeps its place; one on the move, and units near each other that turn, take the middle of the men, unless it is water, a rock or, for the
    /// besieger, the castle. `[I]` ours, C437: `Battle_FormationKey` (`0x0043C77A`) turns its one unit round its own middle `[V]`.
    pub(super) fn place_kept(&self, unit: usize, ids: &[usize], verb: Verb) -> Option<(i16, i16)> {
        let halts = matches!(verb, Verb::Stop | Verb::Hold);
        if !halts && !matches!(verb, Verb::Line | Verb::Column) || !self.is_foot(unit) {
            return None;
        }
        let dest = self.unit_dest(unit);
        // [I] ours, C437: units sent to different places stop apart.
        let with = if halts { self.block_units(unit)? } else { ids.to_vec() };
        if halts && self.members(unit).iter().all(|&m| self.at_rest(m)) && self.holds_its_place(unit, &with) {
            return Some(dest);
        }
        let foot: Vec<usize> = ids.iter().copied().filter(|&u| self.is_foot(u) && with.contains(&u)).collect();
        // [I] ours, C437: units that charged stop together, apart from those that stayed.
        let went = |u: usize| self.members(u).iter().any(|&m| matches!(self.sim.figures[self.fighters[m].sim].state, State::Standing | State::Chasing | State::Melee));
        let foot: Vec<usize> = foot.into_iter().filter(|&u| !halts || went(u) == went(unit)).collect();
        // A block already there turns round its own centre, which its last row puts a cell from the mean.
        let there = foot.iter().all(|&u| self.unit_dest(u) == dest).then_some(dest);
        self.gather(unit, &foot, there)
    }

    fn charge_is_over(&self, i: usize) -> bool {
        self.sim.figures[self.fighters[i].sim].state == State::Standing
    }

    /// Whether the men of `with`, all of them so that its units stay together, have places in the block it forms at `unit`'s destination. With `reform_gate` set they have not been sent there
    /// yet: after a move they rest at the last order's place, after a stop at this one's.
    /// A man whose charge is over (`State::Standing`) stands where he fought, and his target is an enemy's old cell
    /// (`BattleMan_StateChase` `0x00483E55`, `00480000.c:1667-1669`). `[I]` ours, C437.
    fn holds_its_place(&self, unit: usize, with: &[usize]) -> bool {
        if !self.units.get(unit).reform_gate && !self.members(unit).into_iter().any(|m| self.charge_is_over(m)) {
            return true;
        }
        let men: Vec<usize> = with.iter().flat_map(|&u| self.members(u)).collect();
        let slots = self.block_slots(with, self.unit_dest(unit), men.len()).unwrap_or_default();
        men.into_iter().all(|m| {
            let f = &self.fighters[m];
            let (x, y) = if self.charge_is_over(m) { (f.x, f.y) } else { f.target };
            slots.contains(&(x as i32, y as i32))
        })
    }

    /// The middle of `foot`'s men, or `there` when it is within 2 cells of that, if `unit` is near enough to join them and a man can stand on it.
    /// `[I]` ours, C437.
    pub(super) fn gather(&self, unit: usize, foot: &[usize], there: Option<(i16, i16)>) -> Option<(i16, i16)> {
        if foot.len() < 2 || !foot.contains(&unit) {
            return None;
        }
        let men: Vec<usize> = foot.iter().flat_map(|&u| self.members(u)).collect();
        let (x, y) = middle(men.iter().map(|&m| &self.fighters[m]));
        let mut middle = (x as i16, y as i16);
        if let Some(t) = there.filter(|t| chebyshev(middle.0, middle.1, t.0, t.1) <= 2) {
            middle = t;
        }
        let u = self.units.get(unit);
        let (x, y) = (middle.0 as usize, middle.1 as usize);
        let cell = self.field.at(x, y);
        let usable = !self.dest_is_water(middle) && !cell.path_blocked() && !(u.side == SIDE_B && self.is_castle(x, y));
        (usable && chebyshev(u.x, u.y, middle.0, middle.1) as i32 <= GATHER).then_some(middle)
    }
}
