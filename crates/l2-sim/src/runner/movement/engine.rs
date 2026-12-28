//! `BattleMan_Step`'s engine arm (`0x0048F1DD`, `00480000.c:6435-6451`, `:6570-6592`): a tower,
//! a ram or a catapult tests the leading edge of its 3 x 3 (`Cell_TryEnterEngine`
//! `0x00490C59`), side-steps by `FUN_004912EC` (`0x004912EC`) and never asks for a route:
//! `BattleMan_SetPath`'s one caller is the men's arm, `:6559`.

#![allow(unused_imports)]
use crate::pathfind::Pos;
use l2_net::Quirk;
use super::sidestep::PARK;
use crate::runner::*;
use crate::*;

/// `Cell_TryEnterEngineOrtho` (`0x00490FA2`) and `Cell_TryEnterEngineDiag` (`0x00491147`): 1, 2
/// and the ram's 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    Clear,
    Refused,
    Wall,
}

impl BattleRunner {
    /// `BattleMan_Step` `0x0048F1DD` for `isSiegeEngine`. 6 is state 14, `:6441-6443`; 1 clears
    /// `+0x195`, `:6449`; otherwise `FUN_00491492`, `FUN_004912EC`, then `field_0x169 < 3` gives the
    /// destination up before the side-step is taken, `:6570-6578`.
    pub(crate) fn engine_step(&mut self, i: usize, next: Pos) {
        let (x, y) = (self.fighters[i].x, self.fighters[i].y);
        let Some(dir) = facing_from_delta(next.x as i32 - x as i32, next.y as i32 - y as i32) else {
            return;
        };
        // [V] `BattleMan_SetPath` (`0x00472875`, called at `00480000.c:6559`) is never reached for an engine, so `onRoute` is 0.
        // [D] ours: a save from before #239 may hold a route
        self.fighters[i].drop_route();
        match self.engine_edge(i, dir) {
            Edge::Clear => {
                self.fighters[i].hand = 0;
                self.engine_move(i, dir);
            }
            // `:6442-6444` writes `state = 0xE` and nothing else; `BattleMan_StateRamGate` (`0x00484A0C`), [`Self::ram_gate`], hits from the next frame
            Edge::Wall => {
                let sim = self.fighters[i].sim;
                self.sim.figures[sim].state = State::Battering;
            }
            Edge::Refused => {
                if self.fighters[i].troop == Troop::SiegeTowers && self.dock_tower(i) {
                    return;
                }
                let side = self.engine_side_step(i, dir);
                let f = &mut self.fighters[i];
                if chebyshev(f.x as i16, f.y as i16, f.target.0 as i16, f.target.1 as i16) < 3 {
                    f.target = (f.x, f.y);
                    return;
                }
                match side {
                    Some(d) => self.engine_move(i, d),
                    None => {
                        f.anim = Motion::Idle;
                        f.delay = PARK;
                    }
                }
            }
        }
    }

    /// `FUN_004912EC` (`0x004912EC`): `dir + k` then `dir - k` for k = 1, 2, 3, taking the first
    /// the edge test answers 1 to. `+0x195` keeps the hand once one is taken; three misses clear it.
    fn engine_side_step(&mut self, i: usize, dir: u8) -> Option<u8> {
        let (mut up, mut down) = (dir, dir);
        for _ in 0..3 {
            up = (up + 1) & 7;
            down = (down + 7) & 7;
            let hand = self.fighters[i].hand;
            if hand != 2 && self.engine_edge(i, up) == Edge::Clear {
                self.fighters[i].hand = 1;
                return Some(up);
            }
            if hand != 1 && self.engine_edge(i, down) == Edge::Clear {
                self.fighters[i].hand = 2;
                return Some(down);
            }
        }
        self.fighters[i].hand = 0;
        None
    }

    /// `Cell_TryEnterEngine` (`0x00490C59`): two cells from the map's edge is 2; then per edge
    /// cell, in the leaf's order (`00490000.c:479-497`): a level apart by more than one, `0x90`,
    /// `0x20`, `0x40`, a figure. A wall or a raised bridge is 6 for troop 9 and 2 for the rest.
    pub(crate) fn engine_edge(&self, i: usize, dir: u8) -> Edge {
        let (x, y) = (self.fighters[i].x as i32, self.fighters[i].y as i32);
        let (lo, hi) = (2, DIM as i32 - 2);
        let off_edge = match dir {
            0 => y < lo,
            1 => x >= hi || y < lo,
            2 => x >= hi,
            3 => x >= hi || y >= hi,
            4 => y >= hi,
            5 => x < lo || y >= hi,
            6 => x < lo,
            _ => x < lo || y < lo,
        };
        if off_edge {
            return Edge::Refused;
        }
        let own = self.field.cells[y as usize * DIM + x as usize].elevation as i32;
        let edge: &[(i32, i32)] = if dir & 1 == 0 {
            &crate::siege::ENGINE_EDGE_ORTHO[dir as usize]
        } else {
            &crate::siege::ENGINE_EDGE_DIAG[dir as usize]
        };
        let mut figures = 0;
        for &(dx, dy) in edge {
            let (cx, cy) = (x + dx, y + dy);
            if !(0..DIM as i32).contains(&cx) || !(0..DIM as i32).contains(&cy) {
                return Edge::Refused;
            }
            let c = cy as usize * DIM + cx as usize;
            let cell = self.field.cells[c];
            let e = cell.elevation as i32;
            if e < own - 1 || e > own + 1 {
                return Edge::Refused;
            }
            if cell.flags & terrain::flag::NO_ENTRY != 0 {
                return Edge::Refused;
            }
            if cell.flags & (crate::siege::FLAG_WALL | crate::siege::FLAG_DRAWBRIDGE) != 0 {
                return match self.fighters[i].troop {
                    Troop::BatteringRams => Edge::Wall,
                    _ => Edge::Refused,
                };
            }
            if self.occupant[c].is_some() {
                figures += 1;
            }
        }
        if figures == 0 {
            Edge::Clear
        } else {
            Edge::Refused
        }
    }

    /// The tail of `BattleMan_Step`, `00480000.c:6581-6588`: `dirc = dir` and `FUN_00491B1F`.
    /// `FUN_00488436` turns a tower's polar facing from `dirc`. A figure on the cell the centre
    /// moves to stops it, a body excepted: an index here is a key, [D] ours.
    fn engine_move(&mut self, i: usize, dir: u8) {
        let (dx, dy) = FACING_DELTA[dir as usize];
        let f = &mut self.fighters[i];
        let next = Pos::new((f.x as i32 + dx) as u8, (f.y as i32 + dy) as u8);
        let turned = f.facing != dir;
        f.facing = dir;
        if turned && f.troop == Troop::SiegeTowers {
            f.polar = crate::siege::tower_polar(dir, f.polar);
        }
        let dst = next.y as usize * DIM + next.x as usize;
        if self.occupant[dst].is_some_and(|o| !self.is_alive(o as usize)) {
            self.occupant[dst] = None;
        }
        if let Some(o) = self.occupant[dst] {
            // [D] C354, B340 fixed: an enemy man in its way who is in no duel fights it; parked, it would stay for good.
            // `FUN_00491B1F` (`0x00491B1F`, `00490000.c:876`) moves the engine onto him [V]
            let o = o as usize;
            if self.may_be_stopped_by(i, o) {
                self.step_at_enemy(o, i);
                return;
            }
            let f = &mut self.fighters[i];
            f.anim = Motion::Idle;
            f.delay = PARK;
            return;
        }
        self.move_into(i, next);
    }

    fn may_be_stopped_by(&self, i: usize, o: usize) -> bool {
        let owner = |k: usize| self.sim.figures[self.fighters[k].sim].owner;
        !self.ai.quirks.reproduces(Quirk::EnginesCannotBeReached)
            && !self.fighters[o].troop.is_siege()
            && owner(o) != owner(i)
            && self.sim.figures[self.fighters[o].sim].state != State::Melee
    }
}
