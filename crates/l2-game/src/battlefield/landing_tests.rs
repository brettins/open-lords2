//! A network seat's cry and camera read the op's applied result, not the
//! selection standing when it was queued; an order's cry reads the men picked as it lands. `docs/netcode.md` §4.

use super::*;
use l2_sim::runner::{Army, BattleRunner};
use l2_sim::Troop;

const ALL: BattleOp = BattleOp::Pick { lo: (0, 0), hi: (254, 254), commit: true };

fn seat() -> LiveBattle {
    let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
    let runner = BattleRunner::deploy_armies(
        field,
        0x5EED,
        Army { troops: &[(Troop::Peasants, 20u16)], owner: 2, human: true },
        Army { troops: &[(Troop::Archers, 20u16)], owner: 1, human: true },
    );
    let mut b = LiveBattle::new(runner, 0, 0, 0, None, 1, 1);
    b.paused = false;
    b.deferred = true;
    b
}

fn land(b: &mut LiveBattle) {
    for op in std::mem::take(&mut b.outbox) {
        b.apply(1, op);
    }
}

/// Ablation: `self.cry(class)` in `LiveBattle::landed` (no cry), or
/// `self.landed(&op)` in `apply`.
#[test]
fn a_queued_pick_cries_with_the_troop_it_picked_when_it_lands() {
    let mut b = seat();
    b.act_then(ALL, Follow::Cry { class: cry::SELECTED, if_held: false });
    assert!(b.cries.is_empty(), "the cry waits for the pick to land");
    land(&mut b);
    let archers = Troop::Archers.index() as u8;
    assert_eq!(b.cries, vec![Cry { troop: archers, class: cry::SELECTED }]);
    assert!(b.awaiting.is_empty());
}

/// Ablation: `Follow::Look => self.look_at_selection()` in `landed`, or the
/// `if !self.deferred` in `recall_group` (the camera jumps before the landing).
#[test]
fn a_recalled_group_moves_the_camera_when_it_lands() {
    let mut b = seat();
    b.apply(1, ALL);
    b.look_at_selection();
    let target = b.cam;
    assert!(b.store_group(b'1'));
    b.apply(1, BattleOp::Clear);
    let away = (target.0 ^ 16, target.1 ^ 16);
    b.cam = away;
    assert!(b.recall_group(b'1'));
    assert_eq!(b.cam, away, "no jump before the recall lands");
    land(&mut b);
    assert_eq!(b.cam, target, "FUN_0043C910's jump, on the recalled group");
}

/// `Battle_OrderSelection` (`0x0043C634`) cries before it orders. Ablation: `self.cry(class)` for every op in `landed`.
#[test]
fn a_queued_attack_cries_with_the_men_picked_when_it_was_given() {
    let mut b = seat();
    b.apply(1, ALL);
    let mine: Vec<usize> = b.runner.selected_fighters(1).into_iter().collect();
    for &f in mine.iter().take(2) {
        b.runner.fighters[f].troop = Troop::Swordsmen;
        let sim = b.runner.fighters[f].sim;
        b.runner.sim.figures[sim].troop = Troop::Swordsmen;
    }
    assert!(mine.len() > 4, "archers are the most");
    let foe = (0..b.runner.fighters.len()).find(|f| !mine.contains(f)).expect("a peasant");
    let cell = (b.runner.fighters[foe].x, b.runner.fighters[foe].y);
    b.act_then(BattleOp::Order { cell, target: Some(foe), woodland: false }, Follow::Cry { class: cry::ATTACK, if_held: false });
    land(&mut b);
    assert_eq!(b.picked_count(), 2, "the archers stay behind");
    assert_eq!(b.cries, vec![Cry { troop: Troop::Archers.index() as u8, class: cry::ATTACK }]);
}
