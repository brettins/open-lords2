//! #600, B76, C417: Autocalc in a network battle counts the men still standing; Retreat, and a single-player Autocalc, do not.

use crate::battle_handover::{fighting, host};
use crate::seats::{assets, two_worlds};
use l2_game::battlefield::BattleOp;
use l2_game::{command as cmd, turn};
use l2_game::net::NetGame;
use l2_kingdom::tables::Tables;
use l2_net::PlayerSlot;
use l2_sim::SIDE_B;

/// Realm 1's 300 peasants attack realm 2's 300, and each of realm 1's figures is cut to one man.
/// Returns both armies' men once `op` has settled the battle; a side that lost has no army.
fn settled(assets: &mut l2_game::game::Assets, network: bool, loaded: bool, op: BattleOp) -> (Option<i32>, Option<i32>) {
    let mut sim = fighting(two_worlds(assets).0, 1, 2);
    if loaded {
        let seats = sim.game.seats.clone();
        let saved = l2_game::save::encode(&sim.game);
        sim = NetGame::new(l2_game::save::decode(&saved, Tables::DEFAULT).expect("the save reads"));
        sim.game.seats = seats;
    }
    sim.game.multiplayer = network;
    let b = sim.game.battle.as_deref_mut().unwrap();
    let (a, d) = (b.attacker, b.defender);
    for f in b.runner.fighters.iter().filter(|f| f.side == SIDE_B) {
        b.runner.sim.figures[f.sim].men = 1;
    }
    sim.game.apply(PlayerSlot::new(1), &cmd::BattleOrder { op: op.clone() }.into());
    assert!(!sim.game.battle.as_deref().unwrap().autocalc, "the defender's seat has no choice");
    sim.game.apply(host(), &cmd::BattleOrder { op }.into());
    assert!(sim.game.battle.as_deref().unwrap().autocalc);
    sim.game.apply(host(), &cmd::FinishBattle {}.into());
    assert!(sim.game.battle.is_none(), "the battle is settled");
    let r = turn::pending_report(&sim.game).expect("a report").clone();
    assert_eq!((r.attacker_men.0, r.defender_men.0), (300, 300), "the bracketed counts are the armies that marched on");
    assert_eq!((r.attacker_roster.0[0], r.defender_roster.0[0]), (300, 300));
    let men = |u: usize| sim.game.kingdom.campaign.units.get(u).map(|u| u.men);
    (men(a), men(d))
}

/// `FUN_0043BDCD` (`0x0043BDCD`, `00430000.c:6899-6901`). Ablations: `turn::write_back` in `BattleOrder::run`;
/// `marched_on` in `settle_question`; `hold_question` in `write_back` (loaded).
#[test]
fn a_network_autocalc_keeps_the_dead() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    for loaded in [false, true] {
        let (attacker, defender) = settled(&mut assets, true, loaded, BattleOp::Autocalc);
        assert_eq!(attacker, None, "the dead came back and won");
        assert!(defender.is_some_and(|m| m > 200), "300 men lose few to a handful: {defender:?}");
    }
}

/// `FUN_0043BB68` sends `0x3E`, `Battle_GiveUp` alone; a tie is the attacker's (`Battle_AutoResolve`
/// `0x004AAD07`) [V]. Ablations: `self.op == BattleOp::Autocalc`, `game.multiplayer` in `BattleOrder::run`.
#[test]
fn a_network_retreat_and_a_lone_autocalc_settle_the_armies_that_marched_on() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    for (network, op) in [(true, BattleOp::Retreat), (false, BattleOp::Retreat), (false, BattleOp::Autocalc)] {
        let (attacker, defender) = settled(&mut assets, network, false, op.clone());
        assert!(attacker.is_some_and(|m| m > 0) && defender.is_none(), "{network} {op:?}: {attacker:?} {defender:?}");
    }
}

/// Ablation: `!b.autocalc` in `settle_unseated`.
#[test]
fn a_retreat_stands_when_its_player_then_leaves() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    let mut sim = fighting(two_worlds(&mut assets).0, 2, 3);
    let b = sim.game.battle.as_deref_mut().unwrap();
    let attacker = b.attacker;
    for f in b.runner.fighters.iter().filter(|f| f.side == SIDE_B) {
        b.runner.sim.figures[f.sim].men = 1;
    }
    sim.game.apply(PlayerSlot::new(1), &cmd::BattleOrder { op: BattleOp::Retreat }.into());
    sim.game.apply(host(), &cmd::ToComputer { realm: 2 }.into());
    assert!(sim.game.battle.is_none());
    assert!(sim.game.kingdom.campaign.units.get(attacker).is_some(), "the leaver's dead were written back");
}
