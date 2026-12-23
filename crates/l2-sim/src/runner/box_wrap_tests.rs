//! BNEW-box-wrap: `BattleMen_SelectInBox` (`0x00479B58`, `00470000.c:4169-4215`) walks a flat offset.

use super::blank_field;
use super::*;
use l2_net::Quirk;

fn battle(fixed: bool) -> BattleRunner {
    let mut r = BattleRunner::deploy_armies(
        blank_field(),
        0x5EED,
        Army { troops: &[(Troop::Swordsmen, 4)], owner: 1, human: true },
        Army { troops: &[(Troop::Peasants, 4)], owner: 2, human: true },
    );
    r.ai.quirks.set_reproduced(Quirk::BoxWrapsPastLastColumn, !fixed);
    r
}

fn put(r: &mut BattleRunner, i: usize, at: (u8, u8)) {
    let old = r.fighters[i].y as usize * DIM + r.fighters[i].x as usize;
    if r.occupant[old] == Some(i as u16) {
        r.occupant[old] = None;
    }
    (r.fighters[i].x, r.fighters[i].y) = at;
    r.occupant[at.1 as usize * DIM + at.0 as usize] = Some(i as u16);
}

fn chosen(r: &BattleRunner, i: usize) -> bool {
    r.sim.figures[r.fighters[i].sim].selected != 0
}

fn mine_and_theirs(r: &BattleRunner) -> (usize, usize, usize) {
    let own = |i: &usize| r.sim.figures[r.fighters[*i].sim].owner == 1;
    let mut mine = (0..r.fighters.len()).filter(own);
    let foe = (0..r.fighters.len()).find(|i| !own(i)).expect("an enemy");
    (mine.next().expect("a man"), mine.next().expect("a second man"), foe)
}

/// Ablation, run: `x1.min(DIM - 1)` regardless of `wraps` in `select_box`.
#[test]
fn a_box_past_column_79_takes_the_next_rows_first_cells() {
    let mut r = battle(false);
    let (a, b, foe) = mine_and_theirs(&r);
    put(&mut r, a, (2, 11));
    put(&mut r, b, (5, 11));
    put(&mut r, foe, (3, 11));
    r.select_box(1, (78, 10), (84, 10));
    assert!(chosen(&r, a), "column 82 of row 10 is column 2 of row 11");
    assert!(!chosen(&r, b), "column 85 is never reached");
    assert!(!chosen(&r, foe), "an enemy is never taken");
}

/// Ablation, run: `wraps` as `true` always.
#[test]
fn fixed_the_box_stops_at_the_last_column() {
    let mut r = battle(true);
    let (a, b, _) = mine_and_theirs(&r);
    put(&mut r, a, (2, 11));
    put(&mut r, b, (79, 10));
    r.select_box(1, (78, 10), (84, 10));
    assert!(!chosen(&r, a));
    assert!(chosen(&r, b), "the real cells of the box still count");
}

/// Ablation, run: `.get(..)` as an index in `select_box` panics past the last row.
#[test]
fn a_wrapped_box_on_the_last_row_reads_nothing_past_the_field() {
    let mut r = battle(false);
    let (a, _, _) = mine_and_theirs(&r);
    put(&mut r, a, (79, 79));
    r.select_box(1, (78, 79), (84, 79));
    assert!(chosen(&r, a));
}
