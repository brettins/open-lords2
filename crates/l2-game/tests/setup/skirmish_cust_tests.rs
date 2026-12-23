//! #264: *Cust.* resets the handicaps and does not refill, `FUN_0043DA9E` (`00430000.c:8100`).
use super::skirmish_tests::table;
use l2_game::screens::setup::skirmish::Skirmish;

/// Ablation: the two `edited` writes in `toggle_custom`; the armies then fall back to the table row at
/// handicap 2.
#[test]
fn cust_keeps_both_armies_the_advantage_arrow_made() {
    let t = table();
    let mut s = Skirmish::default();
    s.handicap(1);
    let before = s.fill_armies(&t);
    assert_eq!(s.difficulty, [1, 3]);
    s.toggle_custom(&t);
    assert_eq!(s.difficulty, [2, 2], "the handicaps go back to 2");
    assert_eq!(s.fill_armies(&t), before, "and the two armies stay as the page showed them");
    assert_eq!(s.spare_strength(&t), 0, "DAT_00521C90 is only moved by a +/- arm");
    s.toggle_custom(&t);
    assert_eq!(s.fill_armies(&t), before, "Norm. refills nothing either");
}

/// Every arm that calls `Skirmish_FillArmies` takes the kept armies back to the table.
#[test]
fn a_refill_after_cust_reads_the_table_again() {
    let t = table();
    let mut s = Skirmish::default();
    s.handicap(1);
    let before = s.fill_armies(&t);
    s.toggle_custom(&t);
    s.handicap(2);
    assert_ne!(s.fill_armies(&t), before);
    assert_eq!(s.spare_strength(&t), 0);
}

/// `FUN_0043D9CD` refills only in its unclamped `else`: an arrow at the end of the list keeps the armies.
#[test]
fn an_arrow_at_the_end_of_the_list_keeps_the_armies_cust_kept() {
    let t = table();
    let mut s = Skirmish::default();
    s.handicap(1);
    let before = s.fill_armies(&t);
    s.toggle_custom(&t);
    s.scroll(-1);
    assert_eq!(s.fill_armies(&t), before, "the top is already row 0, so nothing is refilled");
}
