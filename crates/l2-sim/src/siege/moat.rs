#![allow(unused_imports)]
use super::*;
use super::castle::*;
use super::damage::*;
use super::drawbridge::*;
use super::siegetower::*;
use crate::terrain::{Battlefield, Cell, WaterCounters, DIM};

/// **One moat cell is filled in** — `FUN_0047DD86` (`0x0047DD86`), reached from
/// `BattleMan_StateFillMoat` once a figure has tipped [`MOAT_FILL_STEPS`] loads
/// into it.
///
/// ```c
/// surface = 1; flags = 0; frame &= 0x0F;
/// for each of the four orthogonal neighbours:
///     if its surface is 3, 5 or 4  ->  g_siegeApproachScore += 1
/// DAT_0057A0D8 += 1;
/// for every cell of the field at surface 2:
///     FUN_0047DA54(2, 1, 1);
///     if (FUN_0046C2DE(0x4D7610, 0x31)) frame = DAT_00568200 + DAT_0057C8A4;
/// ```
pub fn fill_moat_cell(field: &mut Battlefield, state: &mut SiegeState, cell: usize) -> i32 {
    let counters = WaterCounters::left_by(&field.cells, |c| c.surface == SURFACE_WATER);
    {
        let c = &mut field.cells[cell];
        c.surface = SURFACE_FILLED;
        c.flags = 0;
        c.gfx &= 0x0F;
    }
    let mut score = 0;
    for n in orthogonal_neighbours(cell) {
        if matches!(
            field.cells[n].surface,
            SURFACE_GROUND | SURFACE_BAILEY | SURFACE_RAMPART_WALK
        ) {
            score += 1;
        }
    }
    state.moat_filled = state.moat_filled.saturating_add(1);
    retile_water(field, counters);
    score
}

/// `Moat_Fill` (`0x0047DD86`, `00470000.c:5903-5917`), its sweep: a neighbour counts when it is
/// surface 2 or off the field. `[V]`
fn retile_water(field: &mut Battlefield, mut counters: WaterCounters) {
    for y in 0..DIM {
        for x in 0..DIM {
            let c = y * DIM + x;
            if field.cells[c].surface != SURFACE_WATER {
                continue;
            }
            let mask = crate::terrain::neighbour_mask_where(x, y, true, |i| field.cells[i].surface == SURFACE_WATER);
            if let Some(frame) = counters.frame(mask) {
                field.cells[c].gfx = frame;
            }
        }
    }
}

