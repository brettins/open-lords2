use super::*;
use crate::siege::{collapse_wall, fill_moat_cell, our_castle, smash_walls, SiegeState, FLAG_WALL, SURFACE_RAMPART_WALK, SURFACE_WALL};
use crate::terrain::{flag, tileset};

fn find(f: &Battlefield, surface: u8) -> usize {
    f.cells.iter().position(|c| c.surface == surface).expect("the castle has one")
}

fn again(level: u8, left: &Battlefield) -> (Battlefield, Vec<usize>) {
    let mut f = our_castle(level);
    let posts = lay_ruins(&mut f, &read_ruins(left));
    (f, posts)
}

/// `004a0000.c:6406-6410` and `:6416-6419`. Ablation: the `flags & 2` arm, or the water arm.
#[test]
fn a_collapsed_wall_and_a_filled_ditch_come_back() {
    let (mut first, mut s) = (our_castle(4), SiegeState::castle(4));
    let wall = find(&first, SURFACE_WALL);
    first.cells[wall].surface = SURFACE_RAMPART_WALK;
    collapse_wall(&mut first, &mut s, wall);
    let ditch = find(&first, SURFACE_WATER);
    fill_moat_cell(&mut first, &mut s, ditch);

    let (second, posts) = again(4, &first);
    assert_eq!(second.cells[wall], first.cells[wall], "rubble at ground level, on the ground sheet");
    assert_eq!(second.cells[ditch].surface, SURFACE_FILLED);
    assert_eq!((second.cells[ditch].gfx, second.cells[ditch].flags), (first.cells[ditch].gfx, 0));
    let water = |f: &Battlefield| f.cells.iter().filter(|c| c.surface == SURFACE_WATER).count();
    assert_eq!(water(&second) + 1, water(&our_castle(4)), "and no other ditch cell");
    assert!(posts.is_empty());
}

/// `004a0000.c:6402-6403` copies frame and flags, and no arm sets a smashed wall's surface: a smashed wall lets a man through and is still surface 8, where
/// `Wall_Smash` (`0x0049694F`) had left 5. Ablation: any write of `surface` for a cell with flags 4.
#[test]
fn a_smashed_wall_comes_back_open_on_the_walls_own_surface() {
    let mut first = our_castle(1);
    let wall = find(&first, SURFACE_WALL);
    first.cells[wall].flags |= crate::terrain::flag::OVER_FIGURES;
    smash_walls(&mut first, (wall % DIM) as i32, (wall / DIM) as i32, 0);
    assert_eq!(first.cells[wall].surface, SURFACE_BAILEY);
    let (second, _) = again(1, &first);
    assert_eq!(second.cells[wall].flags & FLAG_WALL, 0);
    assert_eq!(second.cells[wall].surface, SURFACE_WALL);
}

/// `FUN_004917DD` (`0x004917DD`) for each of a tower's four facings: heights, frames and flags as docked, and the
/// ramp's corner for a defence post. Ablation: the `flags & 1` arm leaves the ramp flat.
#[test]
fn a_docked_towers_ramp_comes_back() {
    for d in [0u8, 2, 4, 6] {
        let mut first = Battlefield { cells: vec![Default::default(); CELLS], ..our_castle(0) };
        let whole = first.clone();
        let (x, y) = (40i32, 40i32);
        let (dx, dy) = crate::siege::DOCK_REACH[d as usize];
        let wall = (y + dy) as usize * DIM + (x + dx) as usize;
        lay_tower_ramp(&mut first, x, y, d, wall);
        let mut second = whole;
        let posts = lay_ruins(&mut second, &read_ruins(&first));
        assert_eq!(second.cells, first.cells, "facing {d}");
        assert_eq!(posts, [39 * DIM + 39]);
    }
}

/// `:6421-6426`. Ablation: the surface-7 arm.
#[test]
fn a_burnt_bridge_comes_back_as_ground() {
    let mut whole = our_castle(0);
    (whole.cells[900].surface, whole.cells[900].elevation, whole.cells[900].flags) = (SURFACE_BRIDGE, 2, 4);
    let mut first = whole.clone();
    first.cells[900].flags = 0;
    let mut second = whole.clone();
    lay_ruins(&mut second, &read_ruins(&first));
    let c = second.cells[900];
    assert_eq!((c.surface, c.elevation, c.flags2 & tileset::MASK), (SURFACE_BAILEY, 0, tileset::SECOND));
    let mut standing = whole.clone();
    lay_ruins(&mut standing, &read_ruins(&whole));
    assert_eq!(standing.cells[900], whole.cells[900], "a bridge that stood still stands");
}

/// `flags` is one byte: a siege engine's `0x80` marks (`FUN_0049207E`, `0x0049207E`) at the battle's end are in the file,
/// and nothing between the restore and the first frame clears them, `[V]` from the decompiles. Ablation: mask `0x80` in `read_ruins`.
#[test]
fn an_engine_left_standing_leaves_its_marks() {
    let mut first = our_castle(0);
    first.mark_engine(10, 70, true);
    let (second, _) = again(0, &first);
    assert_eq!(second.cells[70 * DIM + 10].flags & flag::BLOCKED, flag::BLOCKED);
}

/// B358, fixed. The marks are all that goes: no castle's own cells carry `0x80`.
#[test]
fn a_castle_without_the_engines_marks_is_the_castle_left() {
    for level in 0..5 {
        let whole = read_ruins(&our_castle(level));
        assert_eq!(without_engine_marks(&whole), whole, "castle {level}");
    }
    let mut first = our_castle(0);
    first.mark_engine(10, 70, true);
    assert_eq!(without_engine_marks(&read_ruins(&first)), read_ruins(&our_castle(0)));
}

#[test]
fn no_saved_cells_leave_the_castle_whole() {
    let mut f = our_castle(3);
    assert!(lay_ruins(&mut f, &[]).is_empty());
    assert_eq!(f, our_castle(3));
}
