#![allow(unused_imports)]
use super::*;
use super::siege_works::*;
use super::melee::*;
use super::super::*;
use crate::Resume;

impl BattleRunner {
    /// A man's step at a castle cell, `Cell_TryEnter` `0x00490A44` `00490000.c:287-303`:
    ///
    /// ```c
    /// if (flags & 0x40) return 0;
    /// if (flags & 0x20) return (side == 0) ? 1 : 5;   /* 5 -> state 6 */
    /// if (flags & 0x08) { if (side == 4) { g_castleEntered = 1; return 2; } return 0; }
    /// ```
    ///
    /// The level test (`:279-284`), `g_otherBattleMan == 0` (`:285`) and `flags & 0x90` (`:286`)
    /// come first: none of the three arms runs for a cell two levels away, one with a figure on
    /// it, or one under an engine's mark.
    pub(crate) fn strike_castle(&mut self, i: usize, dst: usize) -> bool {
        use crate::siege::{FLAG_KEEP, FLAG_WALL};
        let cell = self.field.cells[dst];
        let src = self.fighters[i].y as usize * DIM + self.fighters[i].x as usize;
        let own = self.field.cells[src].elevation as i32;
        if !crate::movement::can_step_elevation(own, cell.elevation as i32)
            || self.occupant[dst].is_some()
            || self.no_entry_for(i, dst)
        {
            return false;
        }
        if cell.flags & FLAG_WALL != 0 {
            if self.fighters[i].side == SIDE_A {
                return false;
            }
            // `BattleMan_Step` 0x0048F1DD 00480000.c:6436-6440: `delayState = state; state = 6`, and the
            // first hit falls on the next frame [V]. The walk pose is BattleMan_StateWalk's, `:1357`.
            // [D] `:1357` walks him in his old `dirc` and `:6439` turns `dirc2` alone; we carry one facing, already turned
            self.fighters[i].spend_waypoint();
            let sim = self.fighters[i].sim;
            let from = Resume::from_state(self.sim.figures[sim].state);
            self.sim.figures[sim].state = State::AttackingWall(from);
            self.march(i, true);
            return true;
        }
        if cell.flags & FLAG_KEEP != 0 {
            if self.fighters[i].side == SIDE_B {
                self.siege.broke_in = true;
            }
            self.stand(i);
            return true;
        }
        false
    }

    /// `BattleMan_StateAttackWall` (`0x00483A88`), state 6: `role = 1` (`00480000.c:1556`),
    /// `Anim_StrikeA2`, the counters of [`crate::siege::strike_wall`], and
    /// `FUN_0049694F(mapX, mapY, 4)`, `Wall_Smash`, centred on the attacker. C100.
    ///
    /// He leaves for `resume` when no cell beside him is wall (`:1578-1589`). All three
    /// `Cell_NeighbourHasSurface` (`0x00496F72`) calls pass his own `cellOffset` (`0x00483BB6`,
    /// `0x00483C0F`, `0x00483C69`), so they read his own four neighbours and `mapY - 1`,
    /// `mapX +/- 1` only clip `[V]`. A wall met corner to corner is hit once, then he steps again.
    /// `[D]` one call for the three: their clips differ only in the field's outermost rows and columns.
    pub(crate) fn batter(&mut self, i: usize, resume: Resume) {
        let standing =
            self.field.cells[self.fighters[i].y as usize * DIM + self.fighters[i].x as usize].surface;
        let blow = crate::siege::strike_wall(&mut self.siege, standing, false);
        let sim = self.fighters[i].sim;
        self.sim.figures[sim].role = crate::Role::Attacking;
        let facing = self.fighters[i].facing;
        self.strike(i, facing);
        self.wall_blow(i, blow, false);
        let (x, y) = (self.fighters[i].x as i32, self.fighters[i].y as i32);
        if !crate::fire::neighbour_has_surface(&self.field, x, y, crate::siege::SURFACE_WALL) {
            self.sim.figures[sim].state = resume.state();
        }
    }

    /// `BattleMan_StateRamGate` (`0x00484A0C`, `00480000.c:1909-1941`), state 14: `FUN_0048895E`,
    /// twenty hits on the counter of the surface the ram stands on, and no role. It leaves for
    /// state 11 (`FUN_0048437E`, `0x0048437E`, a pose and no step) when it has opened a rampart,
    /// when it stands on surface 5 with a second gap open, or when it is off surface 5 with the
    /// gate open. `[V]` [D] ours: state 11 keeps `tgX`/`tgY`; ours has one state for 10 and 11, so
    /// the halt gives the destination up as [`Self::engine_step`] does at `:6576`, and the next
    /// `Formation_SendFigure` ([`Self::send_figure`], `0x00489B8D`) gives it one again.
    pub(crate) fn ram_gate(&mut self, i: usize) {
        let standing =
            self.field.cells[self.fighters[i].y as usize * DIM + self.fighters[i].x as usize].surface;
        self.engine_work(i);
        let blow = crate::siege::strike_wall(&mut self.siege, standing, true);
        self.wall_blow(i, blow, true);
        let on_rampart = standing == crate::siege::SURFACE_BAILEY;
        let leaves = blow == crate::siege::WallBlow::RampartBreached
            || (on_rampart && self.siege.ramparts_breached > 1)
            || (!on_rampart && self.siege.gate_breached);
        if leaves {
            let sim = self.fighters[i].sim;
            self.sim.figures[sim].state = State::Idle;
            let f = &mut self.fighters[i];
            f.target = (f.x, f.y);
        }
    }

    fn wall_blow(&mut self, i: usize, blow: crate::siege::WallBlow, is_ram: bool) {
        let (ax, ay) = (self.fighters[i].x as i32, self.fighters[i].y as i32);
        let score = crate::siege::wall_score(&self.siege, blow, is_ram);
        self.ai.breach_score += score;
        self.ai.approach_score += score;
        if blow == crate::siege::WallBlow::Absorbed {
            return;
        }
        // `FUN_0049694F` opens with `Sound_PlayFile("bathit2.wav", 0, 0)`
        self.sim.cues.wall_smashed();
        crate::siege::smash_walls(&mut self.field, ax, ay, crate::siege::SMASH_RADIUS);
        self.rebuild_blocked();
    }

    /// `FUN_0048EE46` — file a cell in the twenty-entry defence-post table.
    pub(super) fn register_defence_posts(&mut self, cell: usize) {
        for n in crate::siege::orthogonal_neighbours(cell) {
            if self.field.cells[n].surface != crate::siege::SURFACE_BAILEY {
                continue;
            }
            if self.ai_field.defence_posts.contains(&n) {
                continue;
            }
            if let Some(free) = self.ai_field.defence_posts.iter_mut().find(|p| **p == 0) {
                *free = n;
            }
        }
    }

    pub(in crate::runner) fn rebuild_blocked(&mut self) {
        for (c, cell) in self.field.cells.iter().enumerate() {
            self.blocked[c] = cell.path_blocked();
        }
        self.refresh_ai_surfaces();
    }

    pub(crate) fn refresh_ai_surfaces(&mut self) {
        for (c, cell) in self.field.cells.iter().enumerate() {
            self.ai_field.surface[c] = cell.surface;
            self.ai_field.elevation[c] = cell.elevation;
        }
    }

    pub(crate) fn swap_places(&mut self, a: usize, b: usize) {
        if a == b {
            return;
        }
        let (ax, ay) = (self.fighters[a].x, self.fighters[a].y);
        let (bx, by) = (self.fighters[b].x, self.fighters[b].y);
        self.fighters[a].x = bx;
        self.fighters[a].y = by;
        self.fighters[b].x = ax;
        self.fighters[b].y = ay;
        // BattleMen_SwapPlaces 0x0049005F 00490000.c:59-76 exchanges mapX, mapY, cellOffset, hits
        // and men, and writes neither `walking` nor `dirc`: the bodies stay, the orders cross [D]
        let (sa, sb) = (self.fighters[a].sim, self.fighters[b].sim);
        let (ha, ma) = (self.sim.figures[sa].hits, self.sim.figures[sa].men);
        self.sim.figures[sa].hits = self.sim.figures[sb].hits;
        self.sim.figures[sa].men = self.sim.figures[sb].men;
        self.sim.figures[sb].hits = ha;
        self.sim.figures[sb].men = ma;
        // No Anim_* in the arm (00480000.c:6453-6463): `step_one` stood `a` before `enter`, as
        // BattleMan_StateWalk 0x0048314E does on a 0 (:1359-1360), and `b` stands on his own
        // turn, state 1 (0x00482F91). `cur.onRoute = 0` (:6453) is `friendly_step`'s [D]
        self.occupant[by as usize * DIM + bx as usize] = Some(a as u16);
        self.occupant[ay as usize * DIM + ax as usize] = Some(b as u16);
        // `BattleMan_Step`'s swap arm (`0x0048F1DD`, 00480000.c:6456-6460): `other.state = 1;
        // other.delayState = 3; other.delay = (other & 1) + 1`. See [`Fighter::delay`]. Of the
        // states that reach here ours tells only 17 and a dropped chase's 5 from 3 [D]
        if matches!(self.sim.figures[sb].state, State::Shooting | State::Standing) {
            self.sim.figures[sb].state = State::Idle;
        }
        self.fighters[b].delay = (b & 1) as u8 + 1;
        self.fighters[a].barred = 0;
        self.fighters[b].barred = 0;
    }

}

