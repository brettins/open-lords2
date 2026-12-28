use super::*;
use super::skirmish_tests::{self, page12};
use l2_sim::castle::{self, CastleSheets};

/// Picks list row `row` (0..=5, the rows on show) of the castles and presses *Go*.
fn go(game: &mut Game, assets: &Assets, row: i32) {
    let mut s = page12(game, assets);
    let mut troops = skirmish_tests::table();
    troops.rows.iter_mut().flatten().flatten().for_each(|n| *n = [40, 40, 40, 40, 40, 40, 40, 0, 0, 0, 0]);
    s.set_troops(troops);
    click(&mut s, game, assets, 470, 299 + 7);
    click(&mut s, game, assets, 500, 185 + row * 16 + 7);
    click(&mut s, game, assets, 600, 440);
}

/// `FUN_0042B9C4` (00420000.c:4624) builds row `DAT_0056D590` of `stnfiel2.pl8`. Ablation:
/// `castle::sheet` for `castle::skirmish_sheet` in `go_skirmish`; `mark_skirmish_castle` there.
#[test]
fn go_raises_the_castle_of_the_row_picked() {
    let (mut game, assets) = world!();
    let path = l2_testkit::find(&install().unwrap(), CastleSheets::SKIRMISH_FILE).expect("stnfiel2.pl8");
    let sheets = CastleSheets::parse(&std::fs::read(path).unwrap()).unwrap();
    for row in 0..6u8 {
        go(&mut game, &assets, row.into());
        let r = &game.battle.as_ref().expect("a siege").runner;
        let want = castle::build_skirmish(row, sheets.get(row).unwrap());
        assert!(r.field.cells == want.cells, "row {row}");
        assert_eq!(r.stone_castle(), row >= 4, "row {row}: DAT_004D4B58");
        assert_eq!(r.has_drawbridge(), row == 5, "row {row}: DAT_004D4B18");
    }
}

/// `Battle_GateButton` (`0x0043BBE7`, 00430000.c:6824) says *No drawbridge!* below row 3;
/// from row 3 up `Siege_LowerDrawbridge` (`0x00496B9F`) leaves a row with none without a word.
/// Ablation: `Err(0x6F)` for the `Err(0)`.
#[test]
fn a_castle_with_no_drawbridge_refuses_by_its_row() {
    let (mut game, assets) = world!();
    for (row, want) in [(2, Err(0x6F)), (3, Err(0)), (4, Err(0)), (5, Ok(()))] {
        go(&mut game, &assets, row);
        assert_eq!(game.battle.as_mut().unwrap().press_sally(true), want, "row {row}");
    }
}
