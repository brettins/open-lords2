//! The fifteen castles of `stnfiel2.pl8`, which `Battlefield_BuildCastle` (`0x0047C4BA`,
//! 00470000.c:5130-5137) reads by list row under `DAT_0057A0F0`.

use super::*;
use l2_sim::castle;
use l2_sim::siege::{skirmish_row, DRAWBRIDGE_SKIRMISH, FLAG_DRAWBRIDGE, FLAG_KEEP, STONE_SKIRMISH};
use l2_sim::{BattleRunner, Muster, Session, Troop};

/// Row `row` of the skirmish list, raised as `SetupScreen::go_skirmish` raises it.
fn siege(s: &CastleSheets, row: u8) -> BattleRunner {
    let sheet = s.get(row).unwrap();
    let mut r = BattleRunner::deploy_in_session(
        castle::build_skirmish(row, sheet),
        Some(&castle::tables(sheet)),
        460,
        Muster {
            troops: &[(Troop::Swordsmen, 200u32), (Troop::Peasants, 200), (Troop::Catapults, 2), (Troop::BatteringRams, 1)],
            owner: 1,
            human: false,
            mercenaries: None,
        },
        Muster { troops: &[(Troop::Archers, 60u32)], owner: 2, human: false, mercenaries: None },
        Some(row),
        Session::default(),
    );
    r.mark_skirmish();
    r.mark_skirmish_castle();
    r
}

/// Three tables and the file agree on the castles: rows 5 and 6 hold the frames of the campaign's 3
/// and 4, and `DAT_004D4B18` is 1 on exactly the rows whose field, built wooden or stone by
/// `DAT_004D4B58`, has a cell flagged `0x40`. Ablation: `STONE_SKIRMISH[2] = 1`, and row 2 has a bridge.
#[test]
fn the_rows_with_a_drawbridge_are_the_rows_the_table_names() {
    let campaign = sheets!();
    let Some(s) = file(l2_testkit::install_dir(), CastleSheets::SKIRMISH_FILE) else {
        l2_testkit::skip!("no {}", CastleSheets::SKIRMISH_FILE);
    };
    assert_eq!(s.len(), STONE_SKIRMISH.len());
    assert_eq!(s.get(5).unwrap().frames, campaign.get(3).unwrap().frames);
    assert_eq!(s.get(6).unwrap().frames, campaign.get(4).unwrap().frames);
    for row in 0..15u8 {
        let sheet = s.get(row).unwrap();
        let field = castle::build_skirmish(row, sheet);
        let has = |flag: u8| field.cells.iter().any(|c| c.flags & flag != 0);
        assert_eq!(has(FLAG_DRAWBRIDGE), skirmish_row(&DRAWBRIDGE_SKIRMISH, row), "row {row}");
        assert!(has(FLAG_KEEP), "row {row}: a keep to storm");
        let t = castle::tables(sheet);
        for slot in [0, 1, 4, 8] {
            assert_ne!(t.deploy_side0[slot], (0, 0), "row {row}: garrison slot {slot}");
        }
        assert!(t.deploy_side4.iter().all(|&p| p != (0, 0)), "row {row}: the besieger's slots");
    }
}

/// `Siege_LowerDrawbridge` (`0x00496B9F`, 00490000.c:2702) answers by the row even where a cell is
/// flagged `0x40`. Ablation: `drawbridge_lowers` out of `lower_drawbridge`.
#[test]
fn the_row_decides_whether_the_bridge_comes_down() {
    let _ = sheets!();
    let s = file(l2_testkit::install_dir(), CastleSheets::SKIRMISH_FILE).unwrap();
    for row in 0..15u8 {
        let mut r = siege(&s, row);
        r.field.cells[0].flags = FLAG_DRAWBRIDGE;
        let want = skirmish_row(&DRAWBRIDGE_SKIRMISH, row);
        assert_eq!(r.lower_drawbridge(), want, "row {row}");
        assert_eq!(r.siege.drawbridge_down, want, "row {row}");
    }
}

/// `Order_ToCastleObjective` (`0x0048BFF9`) reads the row; the sheets follow `DAT_004D4B58`, and a
/// save carries both. Ablation: the assignment in `mark_skirmish_castle`, and row 3 answers stone.
#[test]
fn a_skirmish_castle_keeps_its_row_and_its_wood_through_a_save() {
    use l2_net::{Canonical, Decode, Encode, Reader};
    let _ = sheets!();
    let s = file(l2_testkit::install_dir(), CastleSheets::SKIRMISH_FILE).unwrap();
    for row in 0..15u8 {
        let r = siege(&s, row);
        assert_eq!(r.ai_field.castle_index, row);
        let mut out = Canonical::recording();
        r.encode(&mut out);
        let bytes = out.finish().bytes.unwrap();
        let back = BattleRunner::decode(&mut Reader::new(&bytes)).unwrap();
        assert_eq!(back.stone_castle(), row >= 4, "row {row}");
    }
    // [D] A skirmish saved before #460 stands on a campaign castle: its index is 13.
    let mut old = siege(&s, 3);
    old.ai_field.castle_index = 13;
    old.field.cells[0].flags = FLAG_DRAWBRIDGE;
    assert!(old.stone_castle() && old.lower_drawbridge());
}
