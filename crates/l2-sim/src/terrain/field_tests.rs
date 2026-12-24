//! `Battlefield_BuildRandom` (`0x0047AAA3`) on a synthesised raster. No asset
//! is committed: every test writes the source bytes it wants.

use super::*;

fn raster() -> Vec<u8> {
    let mut r = vec![0u8; RASTER_BYTES];
    r[20 * DIM + 10] = 0x04;
    r[21 * DIM + 10] = 0x04;
    r[20 * DIM + 12] = 0x43;
    r[60 * DIM + 10] = 0x0F;
    r[61 * DIM + 10] = 0x0F;
    r[60 * DIM + 12] = 0x40;
    r
}

#[test]
fn translation_table_is_battle_md_3_0() {
    let mut r = vec![0u8; RASTER_BYTES];
    let want: [(u8, u8); 12] = [
        (0x00, 1),
        (0x02, 4),
        (0x04, 0x14),
        (0x07, 0x28),
        (0x08, 0x29),
        (0x09, 0x0B),
        (0x0A, 0x0C),
        (0x0F, 0x1E),
        (0x10, 7),
        (0x12, 8),
        (0x14, 9),
        (0x15, 0x0D),
    ];
    for (n, (src, _)) in want.iter().enumerate() {
        r[40 * DIM + 4 + n * 5] = *src;
    }
    r[10 * DIM + 10] = 0x2A;
    r[10 * DIM + 20] = 0x57;
    r[10 * DIM + 30] = 0x6B;
    let f = build_field_with_ids(&r, 7);

    for (n, (src, id)) in want.iter().enumerate() {
        let c = f.at(4 + n * 5, 40);
        if !matches!(*src, 0x10 | 0x12 | 0x14) {
            assert_eq!(c.terrain, *id, "source {src:#04x}");
        }
    }
    let rocks = f.at(10, 10);
    assert_eq!((rocks.terrain, rocks.gfx), (id::ROCKS, 0x2A));
    assert_ne!(rocks.flags & flag::IMPASSABLE, 0);
    let six = f.at(20, 10);
    assert_eq!((six.terrain, six.gfx), (id::UNUSED6, 0x57 + 0x2C));
    assert_ne!(six.flags & flag::IMPASSABLE, 0);
    assert_eq!(f.at(30, 10).terrain, 0x6B);
}

#[test]
fn ablate_the_range_arm() {
    let mut r = vec![0u8; RASTER_BYTES];
    r[10 * DIM + 20] = 0x57;
    let f = build_field(&r, 7);
    let c = f.at(20, 10);
    assert_ne!(c.terrain, 0x57, "without the arm the id would be the source byte");
    assert_eq!(c.gfx, 0x83, "and the frame would be 0, not source + 0x2C");
}

#[test]
fn an_open_field_is_flat() {
    let f = build_field(&raster(), 3);
    assert!(f.cells.iter().all(|c| c.elevation == 0));
}

#[test]
fn markers_fill_the_slot_the_third_cell_names() {
    let f = build_field_with_ids(&raster(), 3);
    assert_eq!(f.deploy_side0[3], (12, 20));
    assert_eq!(f.deploy_side4[0], (12, 60));
    assert_eq!(f.home_side0, (10, 20));
    assert_eq!(f.home_side4, (10, 60));
    for y in 20..22 {
        for x in 10..16 {
            assert_eq!(f.at(x, y).terrain, id::OPEN, "({x}, {y})");
        }
    }
}

/// 00470000.c:4661-4688 (side 0) / :4703-4729 (side 4).
#[test]
fn marker_blocks_fill_the_enemy_end_and_rally_tables() {
    let mut r = raster();
    // 0x04 over 0x07, 0x08 at (x+2, y+1): enemy-end slot 2 at (x+2, y).
    r[30 * DIM + 40] = 0x04;
    r[31 * DIM + 40] = 0x07;
    r[31 * DIM + 42] = 0x08;
    // 0x0F over 0x08, 0x07 at (x+1, y+1), 0x42 at (x+1, y): group 1, index 2.
    r[40 * DIM + 50] = 0x0F;
    r[41 * DIM + 50] = 0x08;
    r[41 * DIM + 51] = 0x07;
    r[40 * DIM + 51] = 0x42;
    let f = build_field_with_ids(&r, 3);
    assert_eq!(f.enemy_end[0][2], (42, 30), "DAT_00544050 slot 2");
    assert!(!f.unwritten.0[0][2] && f.unwritten.0[0][0] && !f.unwritten.1[1][1][2]);
    let mut kept = f.clone();
    kept.keep_unwritten(([[(7, 8); 4]; 2], [[[(9, 10); 3]; 2]; 2]));
    // Ablation: `unwritten` all false in build_field; the slot falls back to the home tile.
    assert_eq!((kept.enemy_end[0][0], kept.rally[0][0][0]), ((7, 8), (9, 10)), ".bss: last battle's");
    assert_eq!((kept.enemy_end[0][2], kept.rally[1][1][2]), ((42, 30), (52, 40)));
    assert_eq!(f.rally[1][1][2], (52, 40), "DAT_00522D60 + 0x18 + 2*8");
    assert_eq!(f.at(40, 30).terrain, id::OPEN, "FUN_0047D79C erases the block");

    let ai = crate::runner::ai_field_for(&f);
    assert_eq!(ai.enemy_end[0][2], (42, 30), "ai_field_for copies the table");
    assert_eq!(ai.rally[1][1][2], (52, 40));
}

#[test]
fn a_lone_marker_cell_claims_no_slot() {
    let mut r = vec![0u8; RASTER_BYTES];
    r[20 * DIM + 10] = 0x04;
    r[20 * DIM + 12] = 0x43;
    let f = build_field_with_ids(&r, 3);
    assert_eq!(f.deploy_side0, [(0, 0); 12]);
    assert_eq!(f.at(10, 20).terrain, field_id::MARKER_SIDE0);
}

#[test]
fn woodland_and_water_take_a_frame_and_a_surface() {
    let mut r = vec![0u8; RASTER_BYTES];
    for y in 30..40 {
        for x in 30..40 {
            r[y * DIM + x] = 0x0A;
            r[y * DIM + x + 20] = 0x09;
        }
    }
    let f = build_field_with_ids(&r, 11);
    let wood = f.at(35, 35);
    assert_eq!((wood.terrain, wood.surface), (id::WOODLAND, 0x0F));
    assert_ne!(wood.gfx, 0);
    let water = f.at(55, 35);
    assert_eq!(water.terrain, id::WATER);
    assert_ne!(water.flags & flag::IMPASSABLE, 0);
    assert_ne!(water.gfx, 0);
}

#[test]
fn parse_reads_sixteen_byte_directory_records() {
    let mut bytes = vec![0u8; 1000 + 2 * RASTER_BYTES];
    for (n, off) in [1000usize, 1000 + RASTER_BYTES].iter().enumerate() {
        let at = n * 0x10 + 0x0C;
        bytes[at] = (off & 0xFF) as u8;
        bytes[at + 1] = ((off >> 8) & 0xFF) as u8;
        bytes[at + 2] = ((off >> 16) & 0xFF) as u8;
    }
    bytes[1000 + RASTER_BYTES] = 0x09;
    let sheets = FieldSheets::parse(&bytes).expect("two whole planes");
    assert_eq!(sheets.len(), 2);
    assert_eq!(sheets.get(1).unwrap()[0], 0x09);
    assert_eq!(sheets.pick(3)[0], sheets.pick(5)[0]);
}

/// `Battlefield_BuildRandom` (`0x0047AAA3`) ends `FUN_0046C7FC(0)` (`00470000.c:4829`).
/// Ablation: drop the clear in `build_field` and this is red.
#[test]
fn a_built_field_carries_no_byte_zero() {
    let mut r = raster();
    r[30 * DIM + 30] = 0x09;
    assert!(build_field_with_ids(&r, 3).cells.iter().any(|c| c.terrain != 0));
    assert!(build_field(&r, 3).cells.iter().all(|c| c.terrain == 0));
}
