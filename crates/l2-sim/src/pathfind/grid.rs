use super::*;
use crate::siege::{FLAG_DRAWBRIDGE, FLAG_WALL, SURFACE_BAILEY};
use crate::terrain::Cell;


pub fn chebyshev(a: Pos, b: Pos) -> u32 {
    let dx = (a.x as i32 - b.x as i32).unsigned_abs();
    let dy = (a.y as i32 - b.y as i32).unsigned_abs();
    dx.max(dy)
}

/// The rule of [`Grid::step_allowed`] on two levels: `Path_Extract` (`0x00472392`, `00470000.c:1074`). `[V]`
pub(crate) fn levels_allow(from: u8, to: u8) -> bool {
    from.abs_diff(to) <= 1
}

impl Grid {
    pub fn open() -> Self {
        Grid {
            step_cost: vec![0; CELLS],
            elevation: vec![0; CELLS],
            blocked: vec![false; CELLS],
            occupied: vec![false; CELLS],
        }
    }

    pub fn block(&mut self, p: Pos) {
        self.blocked[p.index()] = true;
    }

    pub fn occupy(&mut self, p: Pos) {
        self.occupied[p.index()] = true;
    }

    /// `Path_BuildBlockedMap` (`0x00471F45`, `00470000.c:909-954`): an engine writes 998 on its
    /// eight neighbours, whoever owns it; its own cell only through the same-owner rule. `[V]`
    pub fn occupy_around_engine(&mut self, p: Pos) {
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                let (x, y) = (p.x as i32 + dx, p.y as i32 + dy);
                if (dx, dy) != (0, 0) && (0..DIM as i32).contains(&x) && (0..DIM as i32).contains(&y) {
                    self.occupied[y as usize * DIM + x as usize] = true;
                }
            }
        }
    }

    /// `g_pathBlockedTemplate` (999) with `Path_BuildBlockedMap`'s 998 written over it.
    pub(super) fn cost_template(&self) -> Vec<u16> {
        let cells = self.occupied.iter().zip(&self.blocked);
        cells.map(|(&o, &b)| if o { OCCUPIED } else if b { IMPASSABLE } else { 0 }).collect()
    }

    pub fn set_cost(&mut self, p: Pos, cost: u8) {
        self.step_cost[p.index()] = cost;
    }

    /// `Path_BuildStepCost` (`0x00471DA6`, `00470000.c:824-877`), in the original's write order: 100 on a
    /// cell with `0x20` or `0x40`, then 12, 8, 4, 4 down the four rows south of it, the last two three
    /// wide; with `stone` (`DAT_0057C910`), 4 on each surface-5 cell diagonal to such a cell or to one at
    /// elevation 1. `[V]`
    pub fn build_step_cost(cells: &[Cell], stone: bool) -> Vec<u8> {
        const SOUTH: [(usize, u8); 8] = [
            (DIM, 12),
            (2 * DIM, 8),
            (3 * DIM, 4),
            (3 * DIM + 1, 4),
            (3 * DIM - 1, 4),
            (4 * DIM, 4),
            (4 * DIM + 1, 4),
            (4 * DIM - 1, 4),
        ];
        let mut cost = vec![0u8; CELLS];
        // C473: with no wall, drawbridge or stone castle every step costs 0.
        let wall = |c: &Cell| c.flags & (FLAG_WALL | FLAG_DRAWBRIDGE) != 0;
        if !stone && !cells.iter().fold(false, |any, c| any | wall(c)) {
            return cost;
        }
        for (c, cell) in cells.iter().enumerate() {
            if wall(cell) {
                cost[c] = 100;
                for (south, charge) in SOUTH {
                    if let Some(v) = cost.get_mut(c + south) {
                        *v = charge;
                    }
                }
            } else if cell.elevation != 1 {
                continue;
            }
            if stone {
                for (dx, dy) in crate::facing::FACING_DELTA.into_iter().skip(1).step_by(2) {
                    let n = c as i32 + dy * DIM as i32 + dx;
                    if (0..CELLS as i32).contains(&n) && cells[n as usize].surface == SURFACE_BAILEY {
                        cost[n as usize] = 4;
                    }
                }
            }
        }
        cost
    }

    pub fn set_elevation(&mut self, p: Pos, e: u8) {
        self.elevation[p.index()] = e;
    }

    /// `Path_Search` (`0x0047095E`), `Path_LineIsClear` (`0x004710F2`) and `Path_Extract` (`0x00472392`, `00470000.c:1074`)
    /// take one level either way. Level 5 from any height is `Cell_TryEnter`'s alone, [`crate::movement::can_step_elevation`]. `[V]`
    pub(super) fn step_allowed(&self, from: usize, to: usize) -> bool {
        levels_allow(self.elevation[from], self.elevation[to])
    }

/// **`Path_LineIsClear` (`0x004710F2`) as the original writes it**
    /// — and it is not a line
///
    /// > `docs/decisions.md` `C103`.
///
    /// Returns the cost field when the walk reached the destination. `[V]` —
    /// the two rotation directions, the eight-try inner loop, the 80-round cap
    /// and the `step_cost == 0` requirement are all read straight out of it.
    pub fn walk_line(&self, from: Pos, to: Pos) -> Option<Vec<u16>> {
        let mut cost = self.cost_template();
        let di = to.index();
        if cost[di] == OCCUPIED {
            cost[di] = 0;
        } else if cost[di] > OCCUPIED {
            return None;
        }
        self.walk(&mut cost, from, to, |at, n| self.step_allowed(at, n) && self.step_cost[n] == 0);
        (cost[di] != 0).then_some(cost)
    }

    /// `Path_SearchSiege` (`0x00471718`, `00470000.c:586-746`), a moat digger's route: the two walkers of
    /// `Path_LineIsClear` over a map of figures alone, so ditch, wall and height do not turn him. `[V]`
    pub fn walk_siege(&self, from: Pos, to: Pos) -> Search {
        let mut cost: Vec<u16> = self.occupied.iter().map(|&o| if o { OCCUPIED } else { 0 }).collect();
        let di = to.index();
        if cost[di] == OCCUPIED {
            return Search { outcome: Outcome::Unreachable, cost };
        }
        self.walk(&mut cost, from, to, |_, _| true);
        let outcome = if cost[di] != 0 { Outcome::Found } else { Outcome::Unreachable };
        Search { outcome, cost }
    }

    /// The two walkers `Path_LineIsClear` (`0x004710F2`) and `Path_SearchSiege` (`0x00471718`) share:
    /// one turns clockwise, one the other way.
    fn walk(&self, cost: &mut [u16], from: Pos, to: Pos, may_step: impl Fn(usize, usize) -> bool) {
        let (si, di) = (from.index(), to.index());
        cost[si] = 1;
        let mut at = [si, si];
        let mut live = [true, true];
        for _ in 0..80 {
            if cost[di] != 0 || !(live[0] || live[1]) {
                return;
            }
            for w in 0..2 {
                if !live[w] {
                    continue;
                }
                live[w] = false;
                let (cx, cy) = ((at[w] % DIM) as i32, (at[w] / DIM) as i32);
                // `Path_LineIsClear` (`0x004710F2`, `00470000.c:467-500`) seeds by the sign of each axis [V]
                let Some(seed) = crate::facing::dir_from_delta(to.x as i32 - cx, to.y as i32 - cy) else {
                    return;
                };
                let mut dir = seed as i32;
                for _ in 0..8 {
                    let (dx, dy) = crate::facing::FACING_DELTA[dir as usize];
                    let (nx, ny) = (cx + dx, cy + dy);
                    if (0..DIM as i32).contains(&nx) && (0..DIM as i32).contains(&ny) {
                        let n = ny as usize * DIM + nx as usize;
                        if cost[n] == 0 && may_step(at[w], n) {
                            cost[n] = cost[at[w]] + 1;
                            at[w] = n;
                            live[w] = true;
                            break;
                        }
                    }
                    dir = if w == 0 { (dir + 1) & 7 } else { (dir + 7) & 7 };
                }
            }
        }
    }
}
