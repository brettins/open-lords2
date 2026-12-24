#![allow(unused_imports)]
use super::*;
use super::castle::*;
use super::drawbridge::*;
use super::moat::*;
use super::siegetower::*;
use crate::terrain::{Battlefield, Cell, DIM};

/// `BattleMan_StateAttackWall` (`0x00483A88`, `00480000.c:1546-1570`) and `BattleMan_StateRamGate`
/// (`0x00484A0C`, `:1909-1929`): add the hits, then break at `5000 < rampart` or `20000 < gate`. `[V]`
pub fn strike_wall(state: &mut SiegeState, standing_on: u8, is_ram: bool) -> WallBlow {
    let hits = if is_ram { RAM_HITS_PER_FRAME } else { WALL_HITS_PER_MAN };
    if standing_on == SURFACE_BAILEY {
        state.rampart_hits += hits;
    } else {
        state.gate_hits += hits;
    }
    let mut blow = WallBlow::Absorbed;
    if state.rampart_hits > RAMPART_HITS {
        state.rampart_hits = 0;
        state.ramparts_breached += 1;
        blow = WallBlow::RampartBreached;
    }
    if state.gate_hits > GATE_HITS && !state.gate_breached {
        state.gate_breached = true;
        blow = WallBlow::GateBreached;
    }
    blow
}

/// The breach and approach score of one blow: a rampart breach adds none, the gate adds
/// [`GATE_BREACH_SCORE`] once for a ram, and for a man on every hit while `20000 < gate_hits`,
/// the add sitting outside the already-breached guard, B326 (`BattleMan_StateAttackWall` `0x00483A88`, `00480000.c:1570-1576`; `BattleMan_StateRamGate` `0x00484A0C`, `:1929-1933`). `[V]`
pub fn wall_score(state: &SiegeState, blow: WallBlow, is_ram: bool) -> i32 {
    let gate = if is_ram { blow == WallBlow::GateBreached } else { state.gate_hits > GATE_HITS };
    if gate { GATE_BREACH_SCORE } else { 0 }
}

/// **Open the wall** — `Wall_Smash`, `FUN_0049694F` (`0x0049694F`), which both
/// wall-attack states call with a radius of **4** the moment either
/// accumulator crosses its threshold.
///
/// ```c
/// Sound_PlayFile("bathit2.wav");
/// for every cell of the (2*r+1) square around (x, y), clipped at the field edge:
///     if (flags & 0x20) { flags &= ~0x20; surface = 5; frame[+0x280] += 0x10; }
///     if (flags & 0x40) { flags  =  0;    surface = 5; frame       += 0x28; }
/// Path_BuildTerrainTemplate(); Path_BuildStepCost();
/// ```
///
/// * **The wall's graphic bump lands one row south** — `frame[+0x280] += 0x10`
///   — while the drawbridge's lands on the cell itself. Reproduced, because
/// the two are not the same offset in the original and
///   believe that is an accident. [`Cell`] carries no `flags2`, so the two
///   `|= 1` writes are dropped; nothing in this engine reads that byte.
pub fn smash_walls(field: &mut Battlefield, x: i32, y: i32, radius: i32) -> usize {
    let mut opened = 0;
    for cy in (y - radius).max(0)..=(y + radius).min(DIM as i32 - 1) {
        for cx in (x - radius).max(0)..=(x + radius).min(DIM as i32 - 1) {
            let c = cy as usize * DIM + cx as usize;
            let flags = field.cells[c].flags;
            if flags & FLAG_WALL != 0 {
                field.cells[c].flags &= !FLAG_WALL;
                field.cells[c].surface = SURFACE_BAILEY;
                if cy + 1 < DIM as i32 {
                    let s = (cy as usize + 1) * DIM + cx as usize;
                    field.cells[s].gfx = field.cells[s].gfx.wrapping_add(0x10);
                }
                opened += 1;
            }
            if field.cells[c].flags & FLAG_DRAWBRIDGE != 0 {
                field.cells[c].flags = 0;
                field.cells[c].surface = SURFACE_BAILEY;
                field.cells[c].gfx = field.cells[c].gfx.wrapping_add(0x28);
                opened += 1;
            }
        }
    }
    opened
}

/// **What a catapult shot counts against** — the class-3 gate of `Missile_Step`
/// (`0x00492C8B`), `docs/battle.md` §17.7: `elevation != 0 && surface == 4 &&
/// frame > 2`. **Damage is a count, not a flag**: the hit is added to the
/// cell's own byte `+0` and the cell collapses when that byte passes
/// [`crate::missile::WALL_DAMAGE_MAX`]. [`FLAG_WALL`] is the *mover's* byte —
/// `Cell_TryEnter` (`0x00490A44`) returns 5 for it — and says nothing about how
/// damaged a cell is; [`smash_walls`] clears it and leaves the count alone,
///
/// `[V]` on `elevation != 0 && surface == 4`; `frame > 2` has no counterpart, our stand-in raster
/// has no frames [D]. Structure code 8 (`Battlefield_BuildCastle` 0x0047C4BA: surface 8, flags
/// `0x24`, elevation 1) does not count, so a shot cannot bring it down (#9).
pub fn shot_damages_wall(cell: &Cell) -> bool {
    cell.elevation != 0 && cell.surface == SURFACE_RAMPART_WALK
}

/// The radius `BattleMan_StateAttackWall` and `BattleMan_StateRamGate` both
/// pass to [`smash_walls`]. Four, so the square is 9 × 9. `[V]` — the literal
/// at all three call sites.
pub const SMASH_RADIUS: i32 = 4;

/// **A catapult brings a wall cell down** — `Wall_Collapse`, `FUN_0047DFE0`
/// (`0x0047DFE0`).
///
/// ```c
/// surface = 9; flags = 2; elevation = 0; flags2 = (flags2 & 0xE3) | 4;
/// for each of the four orthogonal neighbours still at surface 5:
///     g_siegeBreachScore++;  FUN_0048EE46(nb);  DAT_0056D648++;
/// for every cell of the field at surface 9:
///     FUN_0047DA54(9, 1, 1); FUN_0047DA54(3, 1, 0); FUN_0047DA54(1, 1, 0); FUN_0047DA54(5, 1, 0);
///     if (FUN_0046C2DE(0x4D7930, 0x31)) frame = DAT_00568200 + DAT_0057C8A4;
/// ```
pub fn collapse_wall(field: &mut Battlefield, state: &mut SiegeState, cell: usize) -> i32 {
    {
        let c = &mut field.cells[cell];
        c.surface = SURFACE_COLLAPSED;
        c.flags = 2;
        c.elevation = BREACH_ELEVATION;
        c.to_ground_sheet();
    }
    let mut billed = 0;
    for n in orthogonal_neighbours(cell) {
        if field.cells[n].surface == SURFACE_BAILEY {
            billed += 1;
        }
    }
    state.wall_damage = state.wall_damage.saturating_add(billed as u16);
    retile_rubble(field);
    billed
}

/// `Wall_Collapse` (`0x0047DFE0`), its sweep: `FUN_0047DA54` (`0x0047DA54`)
/// sets a neighbour's bit for surface 9, 3, 1 or 5 and for a cell off the
/// field (its second argument, 1 in all four calls).
fn retile_rubble(field: &mut Battlefield) {
    for y in 0..DIM {
        for x in 0..DIM {
            let c = y * DIM + x;
            if field.cells[c].surface != SURFACE_COLLAPSED {
                continue;
            }
            let mask = crate::terrain::neighbour_mask_where(x, y, true, |i| {
                matches!(
                    field.cells[i].surface,
                    SURFACE_COLLAPSED | SURFACE_GROUND | SURFACE_FIELD | SURFACE_BAILEY
                )
            });
            if let Some(frame) = crate::terrain::rubble_frame(mask) {
                field.cells[c].gfx = frame;
            }
        }
    }
}
