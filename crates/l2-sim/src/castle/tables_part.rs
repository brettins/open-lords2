use super::*;
use crate::siege::{
    FLAG_KEEP, FLAG_WALL,
};
use l2_formats::skr::markers;
use crate::terrain::{Battlefield, DIM};
use crate::AiField;

/// * kind equal to the marker — a deployment slot, index `buf[+2] - 0x40`
///   clamped to `0..=11` (`Marker_DeploySlot`);
/// * side 0's other kinds — a four-bit index, `buf[+0x50 ..= +0x53]` each
///   contributing `8, 4, 2, 1` when it holds **7** (`Marker_Index4Bit`);
/// * side 4's other kinds — a two-bit index from `buf[+0x50]`, `buf[+0x51]`
///   (`Marker_Index2Bit`).
///
/// **[V]**
///
/// `Deploy_SlotForUnitSiege` (`0x004816F9`) reaches only slots 0, 1, 4 and 8,
/// and slots 0, 1, 4 and 8 are exactly the ones every shipped layout fills.
pub fn tables(sheet: &CastleSheet) -> CastleTables {
    assert_eq!(sheet.structures.len(), LAYER_BYTES, "a castle layer is exactly 80 x 80 bytes");
    let mut b = sheet.structures.clone();
    let mut t = CastleTables {
        deploy_side0: [(0, 0); 12],
        deploy_side4: [(0, 0); 12],
        wall_slot: [[(0, 0); 16]; 4],
        approach: [[(0, 0); 4]; 6],
    };
    let index_of = |b: &mut [u8], i: usize, bits: usize| -> usize {
        let mut v = 0usize;
        for k in 0..bits {
            if b.get(i + 0x50 + k) == Some(&7) {
                v += 1 << (bits - 1 - k);
            }
        }
        for k in 0..4 {
            if let Some(x) = b.get_mut(i + 0x50 + k) {
                *x = 0;
            }
        }
        v
    };
    for y in 0..DIM {
        for x in 0..DIM {
            let i = y * DIM + x;
            let marker = b[i];
            if marker != markers::SIDE0 && marker != markers::SIDE4 {
                continue;
            }
            let kind = b[i + 1];
            b[i + 1] = 0;
            if let Some(v) = b.get_mut(i + 3) {
                *v = 0;
            }
            let (px, py) = (x as i16 + 2, y as i16 + 2);
            if marker == markers::SIDE0 {
                if kind == markers::SIDE0 {
                    let slot = (b[i + 2] as i16 - 0x40).clamp(0, 11) as usize;
                    b[i + 0x50] = 0;
                    b[i + 0x51] = 0;
                    t.deploy_side0[slot] = (px, y as i16);
                } else if let Some(g) = group_of(kind) {
                    let k = index_of(&mut b, i, 4);
                    t.wall_slot[g][k] = (px, py);
                }
            } else if kind == markers::SIDE4 {
                let slot = (b[i + 2] as i16 - 0x40).clamp(0, 11) as usize;
                b[i + 0x50] = 0;
                b[i + 0x51] = 0;
                t.deploy_side4[slot] = (px, y as i16);
            } else if kind == 0x43 {
                // `DAT_0055CDD0` … `DAT_0055CDEC`: one point, written into all
                // four lanes of row 2.
                t.approach[2] = [(x as i16, y as i16 - 2); 4];
            } else if let Some(row) = approach_row(kind) {
                let k = index_of(&mut b, i, 2);
                t.approach[row][k] = (px, py);
            }
        }
    }
    t
}

/// Side 0's four wall-slot groups, by their base address: `0x00554180`,
/// `0x00554200`, `0x00554280`, `0x00554380` — `0x80` apart, so kind `0x47`
/// lands in group **4** with group 3 never written.
fn group_of(kind: u8) -> Option<usize> {
    match kind {
        0x40 => Some(0),
        0x41 => Some(1),
        0x44 => Some(2),
        0x47 => Some(3),
        _ => None,
    }
}

/// Side 4's approach rows, `0x20` apart from `0x0055CD90`.
fn approach_row(kind: u8) -> Option<usize> {
    match kind {
        0x40 => Some(0),
        0x41 => Some(1),
        0x47 => Some(3),
        0x44 => Some(5),
        _ => None,
    }
}

/// [`crate::siege::our_castle_ai_field`] is the same shape filled from our
/// stand-in's geometry; every field it marks `[I]` is a `[V]` here, because
/// this is the table `Battlefield_ReadStructureLayer` writes.
///
/// Two of our fields alias one of the original's: `castle_approach[3]` and
/// [`crate::AiField::staging`] are both `0x0055CDF0`, and `castle_approach[2]`
/// and [`crate::AiField::castle_ref`] are both `0x0055CDD0`. They are filled
/// consistently
pub fn ai_field(field: &Battlefield, level: u8, t: &CastleTables, lane: usize, attacker_is_human: bool) -> AiField {
    let mut f = crate::runner::ai_field_for(field);
    f.castle_approach = t.approach;
    f.castle_ref = t.approach[2][0];
    f.staging = t.approach[3];
    f.wall_slot = [t.wall_slot[0], t.wall_slot[1], t.wall_slot[2]];
    // `DAT_0056D590`: `FUN_00497A34` (`0x00497A34`) clears it on the way back to the title (`00490000.c:3273`) [V].
    // [D] ours is always 0; the original can start a campaign with the last skirmish row picked, as `FUN_0043D649` (`00430000.c:7906`) leaves it.
    f.castle_index = 0;
    // `Battlefield_BuildCastle` `0x0047C4BA` 00470000.c:5254-5262, off the staging row this
    // battle's lane stages on — [`super::layout`].
    f.layout = super::layout(&f.staging, lane);
    // `DAT_00542CD4`, the flag two handlers jump their orders to 100 on:
    f.castle_layout_flag = level == 1;
    // `DAT_00553EE4`: one row north and one east of the first curtain block.
    f.castle_objective = [
        keep_objective(field, attacker_is_human).unwrap_or(0),
        first_flagged(field, FLAG_WALL, DIM - 1).unwrap_or(0),
    ];
    f.defence_posts = [0; 20];
    f
}

/// `DAT_00553274`: the first keep cell for a computer's attack, the cell north of it for a player's
/// (`Battlefield_BuildCastle` `0x0047C4BA`, `00470000.c:5241-5250`) `[V]`.
pub fn keep_objective(field: &Battlefield, attacker_is_human: bool) -> Option<usize> {
    first_flagged(field, FLAG_KEEP, if attacker_is_human { DIM } else { 0 })
}

fn first_flagged(field: &Battlefield, flag: u8, back: usize) -> Option<usize> {
    field.cells.iter().position(|c| c.flags & flag != 0).map(|i| i.saturating_sub(back))
}

