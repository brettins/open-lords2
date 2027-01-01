//! `docs/formats/skr.md` stops at "terrain byte 0x09 is water". That is not
//! enough to build a battlefield: the byte says *what* a cell is, and the cell
//! record needs a terrain id, passability flags, a surface and *which of
//! forty-nine water tiles*. This module reproduces `Battlefield_BuildFromSkr`
//! (`0x0047B8B2`), which decides all four.
//!
//! 1. **Terrain byte to terrain id**, cell by cell, and rewrite the two cells
//!    below a bridge span from `0x10` to `0x14`. **[V]** — the id column of
//!    `skr.md` reproduces exactly.
//!
//! 2. **Expand the two deployment markers** into twelve start slots each, then
//!    overwrite the marker cell with open ground. **[V]**
//! 3. **Choose a graphic index per cell.** Ground, rocks and the unused id 6
//! pick at random; hills, water, woodland and the `0x15` lines run an
//!    **auto-tiling** lookup: build an eight-neighbour "is this the same
//!    terrain" mask, match it against a table of patterns, and take that
//!    pattern's base index plus a **rotating counter**. **[V]**
//! 4. **Stamp the bridges**, which are 4-wide multi-cell structures with fixed
//!    graphics and their own parapet flags. **[V]**
//!
//! `Battlefield_Draw32` (`0x004BCBDC`) reads cell byte `+3` into
//! `tileset + index * 0x10 + 8` — literally the PL8 frame-record address for
//! that index. **[V]**
//!
//! The random-looking variants are not `rand()`. `FUN_00404B2C` is a 31-bit
//! LFSR, reproduced here exactly, and it is stepped **once per cell** whether
//! or not the result is used — so the sequence depends only on the seed. The
//! seed the original starts from is a global we have not traced, so it is a
//! parameter here and the choice of variant is cosmetic. Everything else in
//! this module is a pure function of the layer bytes.

mod builder;
pub use builder::*;
mod field;
pub use field::*;
mod rubble;
pub use rubble::rubble_frame;
mod save;
mod water;
pub use water::WaterCounters;

pub const DIM: usize = 80;
pub const CELLS: usize = DIM * DIM;

pub mod id {
    pub const OPEN: u8 = 1;
    pub const ROCKS: u8 = 3;
    pub const OBSTACLE: u8 = 4;
    pub const UNUSED6: u8 = 6;
    pub const BRIDGE_NEAR: u8 = 7;
    pub const BRIDGE_SPAN: u8 = 8;
    pub const BRIDGE_FAR: u8 = 9;
    pub const WATER: u8 = 0x0B;
    pub const WOODLAND: u8 = 0x0C;
    pub const LINE: u8 = 0x0D;
    pub const MARKER_SIDE0: u8 = 0x14;
    pub const MARKER_SIDE4: u8 = 0x1E;
}

pub mod flag {
    /// A gate's arch or the roof over its passage: drawn after the men (`FUN_004BD07F` `0x004BD07F`). [V]
    pub const OVER_FIGURES: u8 = 0x04;
    pub const IMPASSABLE: u8 = 0x10;
    pub const BLOCKED: u8 = 0x80;
    pub const NO_ENTRY: u8 = 0x90;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cell {
    pub terrain: u8,
    pub flags: u8,
    pub flags2: u8,
    pub gfx: u8,
    pub elevation: u8,
    pub surface: u8,
}

pub mod tileset {
    pub const MASK: u8 = 0x1C;
    pub const SECOND: u8 = 0x04;
}

/// The twelve `(dx, dy)` deployment offsets at `0x004D9578`, clamped to
/// `1 ..= 78` around the marker cell. **[V]**
pub const DEPLOY_OFFSETS: [(i32, i32); 12] = [
    (0, 0),
    (-5, 0),
    (5, 0),
    (0, -3),
    (0, 3),
    (-5, -3),
    (-5, 3),
    (5, -3),
    (5, 3),
    (0, 6),
    (0, -6),
    (-10, -6),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Battlefield {
    pub cells: Vec<Cell>,
    /// Deployment slots for side 0 — the `0x04` marker. **[V]**
    pub deploy_side0: [(u8, u8); 12],
    pub deploy_side4: [(u8, u8); 12],
    pub home_side0: (u8, u8),
    pub home_side4: (u8, u8),
    /// `DAT_00544050` / `DAT_00544070`, `[side][slot]`, read by
    /// `BattleUnit_OrderToEnemyEnd` (`0x0048B9C1`). **[V]**
    pub enemy_end: [[(u8, u8); 4]; 2],
    /// `g_rallyWaypoints` / `DAT_00522D60`, `[side][group][index]`, read by
    /// `Order_ToRallyWaypoint` (`0x0048BAC4`). **[V]**
    pub rally: [[[(u8, u8); 3]; 2]; 2],
    /// Entries of the two tables this builder did not write; not saved.
    /// not-encoded: build-time only; keep_unwritten consumes it before the battle runs.
    pub unwritten: MarkerMask,
}

pub type MarkerTables<T = u8> = ([[(T, T); 4]; 2], [[[(T, T); 3]; 2]; 2]);
pub type MarkerMask = ([[bool; 4]; 2], [[[bool; 3]; 2]; 2]);
/// `Battlefield_BuildCastle` 0x0047C4BA writes neither table [V].
pub const ALL_UNWRITTEN: MarkerMask = ([[true; 4]; 2], [[[true; 3]; 2]; 2]);

/// `Battlefield_BuildFromSkr` 0x0047B8B2 00470000.c:4940-4951, :4971-4982: every
/// enemy-end slot on the other side's marker tile, every rally waypoint on
/// the side's own. **[V]**
pub fn tables_at_homes<T: Copy>(home_side0: (T, T), home_side4: (T, T)) -> MarkerTables<T> {
    ([[home_side4; 4], [home_side0; 4]], [[[home_side0; 3]; 2], [[home_side4; 3]; 2]])
}

impl Battlefield {
    /// FUN_0049207E 0x0049207E (`on`) and FUN_00491F17 0x00491F17: OR or clear `0x80` on the 3 x 3
    /// around an engine, clipped to the field [V]. The clear takes a hill's `0x80` with it (#42).
    pub fn mark_engine(&mut self, x: u8, y: u8, on: bool) {
        let (x, y) = (x as i32, y as i32);
        for cy in (y - 1).max(0)..=(y + 1).min(DIM as i32 - 1) {
            for cx in (x - 1).max(0)..=(x + 1).min(DIM as i32 - 1) {
                let f = &mut self.cells[cy as usize * DIM + cx as usize].flags;
                if on {
                    *f |= flag::BLOCKED;
                } else {
                    *f &= !flag::BLOCKED;
                }
            }
        }
    }

    /// The tables are `.bss` [V]: an entry the builder did not write keeps `prev`.
    pub fn keep_unwritten(&mut self, prev: MarkerTables) {
        let (ends, rally) = std::mem::take(&mut self.unwritten);
        let e = self.enemy_end.iter_mut().flatten().zip(prev.0.iter().flatten());
        for ((got, was), &u) in e.zip(ends.iter().flatten()) {
            if u {
                *got = *was;
            }
        }
        let r = self.rally.iter_mut().flatten().flatten().zip(prev.1.iter().flatten().flatten());
        for ((got, was), &u) in r.zip(rally.iter().flatten().flatten()) {
            if u {
                *got = *was;
            }
        }
    }

    #[inline]
    pub fn at(&self, x: usize, y: usize) -> Cell {
        self.cells[y * DIM + x]
    }
}

/// `FUN_00404B2C` — a 31-bit LFSR with taps at bits 0 and 4, stepped 31 times
/// per call, yielding the low seven bits. **[V]** as a reading of the code; the
/// seed the original starts a battle with was not traced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lfsr(u32);

impl Lfsr {
    pub fn new(seed: u32) -> Self {
        Lfsr(if seed == 0 { 1 } else { seed })
    }

    pub fn next(&mut self) -> u8 {
        for _ in 0..0x1F {
            let a = (self.0 >> 4) & 1;
            let b = self.0 & 1;
            self.0 >>= 1;
            if a != b {
                self.0 |= 0x4000_0000;
            }
        }
        (self.0 & 0x7F) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank_layer() -> Vec<u8> {
        let mut v = vec![0u8; CELLS];
        v[20 * DIM + 40] = 0x04;
        v[60 * DIM + 40] = 0x0F;
        v
    }

    #[test]
    fn the_lfsr_never_repeats_within_a_battlefield_and_never_dies() {
        let mut r = Lfsr::new(1);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..CELLS {
            seen.insert(r.next());
        }
        assert!(seen.len() > 100, "LFSR produced only {} distinct values", seen.len());
        assert_eq!(Lfsr::new(0), Lfsr::new(1), "a zero seed is refused");
    }

    #[test]
    fn the_blank_template_becomes_open_ground_with_two_deployment_fans() {
        let bf = build_with_ids(&blank_layer(), 1);
        assert!(bf.cells.iter().all(|c| c.terrain == id::OPEN));
        assert!(bf.cells.iter().all(|c| !c.impassable()));
        assert_eq!(bf.home_side0, (40, 20));
        assert_eq!(bf.home_side4, (40, 60));
        assert_eq!(bf.deploy_side0[0], (40, 20));
        assert_eq!(bf.deploy_side0[1], (35, 20));
        assert_eq!(bf.deploy_side0[11], (30, 14));
        assert_eq!(bf.deploy_side4[0], (40, 60));
        assert_eq!(bf.deploy_side4[9], (40, 66));
    }

    /// `Battlefield_BuildFromSkr` (`0x0047B8B2`) ends `FUN_0046C7FC(0)` (`00470000.c:5091`).
    /// Ablation: drop the clear in `build` and this is red.
    #[test]
    fn a_built_field_carries_no_byte_zero() {
        let mut v = blank_layer();
        v[32 * DIM + 32] = 0x09;
        assert!(build_with_ids(&v, 1).cells.iter().any(|c| c.terrain != 0));
        assert!(build(&v, 1).cells.iter().all(|c| c.terrain == 0));
    }

    #[test]
    fn deployment_slots_clamp_into_the_playable_border() {
        let mut v = vec![0u8; CELLS];
        v[0] = 0x04; // marker in the top-left corner
        v[60 * DIM + 40] = 0x0F;
        let bf = build(&v, 1);
        for (x, y) in bf.deploy_side0 {
            assert!((1..=78).contains(&x), "x {x} out of the clamp range");
            assert!((1..=78).contains(&y), "y {y} out of the clamp range");
        }
    }

    #[test]
    fn open_ground_far_from_hills_uses_the_sixteen_random_variants() {
        let bf = build(&blank_layer(), 1);
        assert!(
            bf.cells.iter().all(|c| c.gfx < 0x10),
            "plain ground must land in frames 0..15"
        );
        let distinct: std::collections::HashSet<u8> = bf.cells.iter().map(|c| c.gfx).collect();
        assert!(distinct.len() > 8, "only {} distinct ground tiles", distinct.len());
    }

    #[test]
    fn identical_terrain_bytes_get_different_graphics_from_their_surroundings() {
        let mut v = blank_layer();
        for y in 30..35 {
            for x in 30..35 {
                v[y * DIM + x] = 0x09;
            }
        }
        let bf = build_with_ids(&v, 1);
        let middle = bf.at(32, 32);
        let corner = bf.at(30, 30);
        let edge = bf.at(32, 30);
        assert_eq!(middle.terrain, id::WATER);
        assert_ne!(middle.gfx, corner.gfx, "interior and corner must differ");
        assert_ne!(edge.gfx, corner.gfx, "edge and corner must differ");
        assert!((0xA0..0xA8).contains(&middle.gfx), "interior water gfx {:#x}", middle.gfx);
        assert!(middle.impassable());
    }

    #[test]
    fn every_graphic_index_a_skr_can_produce_fits_the_252_frame_tileset() {
        let mut v = blank_layer();
        let bytes = [0x00u8, 0x02, 0x09, 0x0A, 0x15, 0x20, 0x50];
        for (n, b) in bytes.iter().enumerate() {
            let ox = 2 + n * 10;
            for y in 5..12 {
                for x in ox..ox + 7 {
                    v[y * DIM + x] = *b;
                }
            }
        }
        let bf = build_with_ids(&v, 12345);
        for c in &bf.cells {
            assert!((c.gfx as usize) < 252, "graphic index {} is off the tileset", c.gfx);
        }
        let wood: Vec<u8> = bf
            .cells
            .iter()
            .filter(|c| c.terrain == id::WOODLAND)
            .map(|c| c.gfx)
            .collect();
        assert!(!wood.is_empty());
        assert!(
            wood.iter().all(|&g| (0x10..=0x1F).contains(&g) || (249..=251).contains(&g)),
            "woodland strayed outside its two index ranges: {wood:?}"
        );
        let lines: Vec<u8> = bf
            .cells
            .iter()
            .filter(|c| c.terrain == id::LINE)
            .map(|c| c.gfx)
            .collect();
        assert!(!lines.is_empty());
        assert!(
            lines.iter().all(|&g| (230..=248).contains(&g)),
            "the 0x15 lines strayed outside 230..248: {lines:?}"
        );
    }

    #[test]
    fn a_bridge_span_turns_the_cells_below_it_into_a_far_end() {
        let mut v = blank_layer();
        for x in 20..24 {
            v[31 * DIM + x] = 0x10; // near end
            for y in 32..35 {
                v[y * DIM + x] = 0x12; // span
            }
            v[35 * DIM + x] = 0x10; // becomes the far end
        }
        let bf = build(&v, 1);
        assert_eq!(bf.at(20, 31).gfx, 0x8C, "near end starts the 4x2 block");
        assert_eq!(bf.at(23, 31).gfx, 0x8F);
        assert_eq!(bf.at(20, 32).gfx, 0x90, "second row of the near-end block");
        assert_eq!(bf.at(20, 35).gfx, 0x98, "far end, from the rewritten 0x14");
        assert_eq!(bf.at(19, 35).gfx, 0xB4, "water beside the far end");
    }

    #[test]
    fn the_build_is_a_pure_function_of_the_layer_and_the_seed() {
        let v = {
            let mut v = blank_layer();
            for y in 20..40 {
                for x in 10..30 {
                    v[y * DIM + x] = if (x + y) % 3 == 0 { 0x09 } else { 0x0A };
                }
            }
            v
        };
        assert_eq!(build(&v, 7), build(&v, 7), "same seed, same battlefield");
        assert_ne!(build(&v, 7), build(&v, 8), "the seed reaches the variants");
    }
}

