//! #600, B76, C417: Autocalc in a network battle counts the men still standing; Retreat does not. Single player's Autocalc is B76's switch.

use crate::fight::{fighting, host};
use crate::seats::{assets, two_worlds};
use l2_game::battlefield::BattleOp;
use l2_game::{command as cmd, turn};
use l2_game::net::NetGame;
use l2_kingdom::tables::Tables;
use l2_net::{PlayerSlot, Quirk};
use l2_sim::SIDE_B;

/// Realm 1's 300 peasants attack realm 2's 300, and each of realm 1's figures is cut to one man.
/// Returns both armies' men once `op` has settled the battle; a side that lost has no army.
fn settled(assets: &mut l2_game::game::Assets, network: bool, loaded: bool, kept: bool, op: BattleOp) -> (Option<i32>, Option<i32>) {
    let mut sim = fighting(two_worlds(assets).0, 1, 2);
    if loaded {
        let seats = sim.game.seats.clone();
        let saved = l2_game::save::encode(&sim.game);
        sim = NetGame::new(l2_game::save::decode(&saved, Tables::DEFAULT).expect("the save reads"));
        sim.game.seats = seats;
    }
    sim.game.multiplayer = network;
    sim.game.kingdom.options.quirks.set_reproduced(Quirk::AutocalcRevivesTheDead, kept);
    sim.game.kingdom.options.quirks.set_reproduced(Quirk::AutocalcIgnoresTheBattle, true);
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

/// `FUN_0043BDCD` (`0x0043BDCD`, `00430000.c:6899-6901`), and B76 fixed alone. Ablations: `turn::write_back` in
/// `BattleOrder::run`; `game.multiplayer` and `is_fixed` there; `marched_on` in `settle_question`; `hold_question` in `write_back` (loaded).
#[test]
fn autocalc_keeps_the_dead_in_a_network_game_and_with_the_bug_fixed() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    for (network, kept) in [(true, true), (true, false), (false, false)] {
        for loaded in [false, true] {
            let (attacker, defender) = settled(&mut assets, network, loaded, kept, BattleOp::Autocalc);
            assert_eq!(attacker, None, "the dead came back and won");
            assert!(defender.is_some_and(|m| m > 200), "300 men lose few to a handful: {defender:?}");
        }
    }
}

/// `FUN_0043BB68` ends in `Battle_GiveUp` alone in both modes; a tie is the attacker's (`Battle_AutoResolve`
/// `0x004AAD07`) [V]. Ablations: `self.op == BattleOp::Autocalc` in `BattleOrder::run`; `is_fixed` there.
#[test]
fn a_retreat_and_the_kept_bug_settle_the_armies_that_marched_on() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    use BattleOp::{Autocalc, Retreat};
    for (network, kept, op) in [(true, false, Retreat), (false, false, Retreat), (false, true, Autocalc)] {
        let (attacker, defender) = settled(&mut assets, network, false, kept, op.clone());
        assert!(attacker.is_some_and(|m| m > 0) && defender.is_none(), "{network} {op:?}: {attacker:?} {defender:?}");
    }
}
