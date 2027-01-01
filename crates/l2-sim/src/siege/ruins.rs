//! `castles.dat`: what a siege did to a castle's cells, kept for the next assault (#515).

use super::{lay_tower_ramp, BREACH_ELEVATION, DOCK_FRAMES, SURFACE_BAILEY, SURFACE_COLLAPSED, SURFACE_FILLED, SURFACE_WATER};
use crate::fire::SURFACE_BRIDGE;
use crate::terrain::{Battlefield, CELLS, DIM};

/// One county's 0x3200 bytes of `castles.dat`, `Castle_SaveRuins` (`0x004AE968`, `004a0000.c:6354-6358`): cell bytes
/// `+3`, the frame, and `+1`, the flags, of every cell in turn. `[V]`
pub fn read_ruins(field: &Battlefield) -> Vec<u8> {
    field.cells.iter().flat_map(|c| [c.gfx, c.flags]).collect()
}

/// B358, fixed: the saved cells without the `0x80` marks of engines that are not there. `FUN_0049207E`
/// (`0x0049207E`) is the only writer of `0x80` on a castle's field. `[V]`
pub fn without_engine_marks(saved: &[u8]) -> Vec<u8> {
    saved.chunks_exact(2).flat_map(|c| [c[0], c[1] & !crate::terrain::flag::BLOCKED]).collect()
}

/// `Castle_LoadRuins` (`0x004AEA70`, `004a0000.c:6399-6434`), over a castle built and classified afresh.
/// Returns the corner cells `FUN_004917DD` files with `DefencePost_Append` (`00490000.c:788`). `[V]`
///
/// ```c
/// frame = saved[0]; flags = saved[1];
/// if (flags & 2)      { surface = 9; elevation = 0; flags2 = flags2 & 0xE3 | 4; }
/// else if (flags & 1) { FUN_004917DD(cell); }            /* a docked tower's ramp */
/// if (flags == 0) {
///     if (surface == 2)      { surface = 1; }
///     else if (surface == 7) { surface = 5; elevation = 0; flags2 = flags2 & 0xE3 | 4; }
/// }
/// ```
pub fn lay_ruins(field: &mut Battlefield, saved: &[u8]) -> Vec<usize> {
    let mut posts = Vec::new();
    for (cell, pair) in saved.chunks_exact(2).enumerate().take(CELLS) {
        let c = &mut field.cells[cell];
        (c.gfx, c.flags) = (pair[0], pair[1]);
        if c.flags & 2 != 0 {
            c.surface = SURFACE_COLLAPSED;
            c.elevation = BREACH_ELEVATION;
            c.to_ground_sheet();
        } else if c.flags & 1 != 0 {
            posts.extend(lay_ramp_again(field, cell));
        } else if c.flags == 0 && c.surface == SURFACE_WATER {
            c.surface = SURFACE_FILLED;
        } else if c.flags == 0 && c.surface == SURFACE_BRIDGE {
            c.surface = SURFACE_BAILEY;
            c.elevation = 0;
            c.to_ground_sheet();
        }
    }
    posts
}

/// `FUN_004917DD` (`0x004917DD`): only the ramp's north-west cell, frame 0x40, 0x43, 0x58 or 0x5B, acts, and it writes
/// what [`lay_tower_ramp`] writes. That sets flag 1 too, on cells the sweep has still to overwrite. `[V]`
/// [D] Neither sets the centre's `flags2 | 0x80` (`00490000.c:761-763`, `:663-665`): our stair is drawn from flag 1.
fn lay_ramp_again(field: &mut Battlefield, corner: usize) -> Option<usize> {
    let d = [0usize, 2, 4, 6].into_iter().find(|d| DOCK_FRAMES[d * 9] == field.cells[corner].gfx)?;
    let (x, y) = ((corner % DIM) as i32 + 1, (corner / DIM) as i32 + 1);
    let (dx, dy) = super::DOCK_REACH[d];
    let (wx, wy) = (x + dx, y + dy);
    // [D] The original has no bound; a ramp whose wall is off the field cannot have docked.
    if !(0..DIM as i32).contains(&wx) || !(0..DIM as i32).contains(&wy) {
        return None;
    }
    lay_tower_ramp(field, x, y, d as u8, wy as usize * DIM + wx as usize);
    Some(corner)
}

#[cfg(test)]
#[path = "ruins_tests.rs"]
mod tests;
