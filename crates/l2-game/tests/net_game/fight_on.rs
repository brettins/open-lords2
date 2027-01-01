//! C445, B381: Autocalc once a battle runs is fought from the field, in place of `Battle_AutoResolve`'s sum (`0x004AAD07`).

use crate::fight::{fighting, host};
use crate::seats::{assets, two_worlds};
use l2_game::battlefield::{BattleOp, Mode};
use l2_game::net::NetGame;
use l2_game::{command as cmd, turn};
use l2_net::{state_hash, Quirk, Simulation, Tick};
use l2_sim::{SIDE_A, SIDE_B};

/// Realm 1's 300 peasants on realm 2's, `ticks` after the pause ends; 0 leaves the pause on.
fn running(assets: &mut l2_game::game::Assets, ticks: u32, kept: bool) -> [NetGame; 2] {
    let (a, b) = two_worlds(assets);
    [a, b].map(|world| {
        let mut sim = fighting(world, 1, 2);
        sim.game.kingdom.options.quirks.set_reproduced(Quirk::GivingUpIgnoresTheBattle, kept);
        if ticks > 0 {
            order(&mut sim, BattleOp::Pause);
            (0..ticks).for_each(|t| sim.step(Tick(10_000 + t), &[]));
            assert!(sim.game.battle.as_deref().unwrap().runner.tick > 0, "the clock runs");
        }
        sim
    })
}

fn order(sim: &mut NetGame, op: BattleOp) {
    sim.game.apply(host(), &cmd::BattleOrder { op }.into());
}

/// Ablations: `live.fight_out()` in `BattleOrder::run`; `self.conclude(c)` in `LiveBattle::fight_out`.
#[test]
fn autocalc_in_a_running_battle_fights_it_out_alike_on_both_machines() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    let mut peers = running(&mut assets, 40, false);
    assert_eq!(state_hash(&peers[0]), state_hash(&peers[1]));
    for sim in &mut peers {
        order(sim, BattleOp::Autocalc);
        let b = sim.game.battle.as_deref().unwrap();
        assert!(!b.autocalc && b.mode == Mode::Outcome, "the banner stands");
        let c = b.conclusion.expect("an end");
        let men = [SIDE_A, SIDE_B].map(|s| b.runner.men_of_side(s));
        assert!(men[usize::from(c.winner == SIDE_A)] == 0 || b.runner.is_decided(), "{men:?} {c:?}");
    }
    assert_eq!(state_hash(&peers[0]), state_hash(&peers[1]), "two machines, one end");
    let [mut sim, _] = peers;
    let b = sim.game.battle.as_deref().unwrap();
    let left = [SIDE_B, SIDE_A].map(|s| b.runner.men_of_side(s) as i32);
    order(&mut sim, BattleOp::SkipOutcome);
    sim.game.apply(host(), &cmd::FinishBattle {}.into());
    let r = turn::pending_report(&sim.game).expect("a report");
    assert_eq!((r.attacker_men, r.defender_men), ((300, left[0]), (300, left[1])), "the men the field left");
}

/// [D] A battle that has ended is not given up, whatever the switches say, and a pause does not hold its banner.
/// Ablations: the `conclusion` test in `BattleOrder::run`; `self.paused = false` in `LiveBattle::fight_out`.
#[test]
fn an_ended_battle_takes_no_autocalc_or_retreat_and_its_banner_runs() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    let [mut sim, _] = running(&mut assets, 40, false);
    order(&mut sim, BattleOp::Pause);
    order(&mut sim, BattleOp::Autocalc);
    let b = sim.game.battle.as_deref().unwrap();
    assert!(b.conclusion.is_some() && !b.paused, "`machine/turns.rs` stops the clock of a paused battle");
    for (op, kept) in [(BattleOp::Autocalc, false), (BattleOp::Autocalc, true), (BattleOp::Retreat, false), (BattleOp::Retreat, true)] {
        sim.game.kingdom.options.quirks.set_reproduced(Quirk::GivingUpIgnoresTheBattle, kept);
        order(&mut sim, op);
        assert!(!sim.game.battle.as_deref().unwrap().autocalc, "{kept}");
    }
}

/// [D] In the opening pause nobody has moved: the same sum as the question's thumb down. And the bug kept.
/// Ablations: `live.runner.tick > 0`; `is_fixed(Quirk::GivingUpIgnoresTheBattle)`.
#[test]
fn autocalc_before_the_clock_runs_or_with_the_bug_kept_is_the_sum() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    for (ticks, kept) in [(0, false), (40, true)] {
        let [mut sim, _] = running(&mut assets, ticks, kept);
        order(&mut sim, BattleOp::Autocalc);
        let b = sim.game.battle.as_deref().unwrap();
        assert!(b.autocalc && b.conclusion.is_none(), "{ticks} {kept}");
    }
}

/// [D] C445: a battle that cannot end is settled by the sum, on the men still standing. Here nobody can take a step.
/// Ablations: `is_fixed(Quirk::GivingUpIgnoresTheBattle)` in `keeps`; `fight_out` answering `true`; `lead_as_one`.
#[test]
fn a_battle_that_never_ends_is_summed_from_the_men_still_standing() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    let [mut sim, _] = running(&mut assets, 1, false);
    sim.game.multiplayer = false;
    sim.game.kingdom.options.quirks.set_reproduced(Quirk::AutocalcRevivesTheDead, true);
    let r = &mut sim.game.battle.as_deref_mut().unwrap().runner;
    r.field.cells.iter_mut().for_each(|c| c.flags |= l2_sim::terrain::flag::NO_ENTRY);
    for f in r.fighters.iter().filter(|f| f.side == SIDE_B) {
        r.sim.figures[f.sim].men = 1;
    }
    order(&mut sim, BattleOp::Autocalc);
    let b = sim.game.battle.as_deref().unwrap();
    assert!(b.autocalc && b.conclusion.is_none());
    assert!(b.runner.tick > l2_game::engagement::FIGHT_OUT_TICKS);
    assert!(b.runner.second_ai.is_none() && b.runner.ai.owner.is_none(), "neither is encoded");
    let (attacker, defender) = (b.attacker, b.defender);
    sim.game.apply(host(), &cmd::FinishBattle {}.into());
    let units = &sim.game.kingdom.campaign.units;
    assert!(units.get(attacker).is_none() && units.get(defender).is_some_and(|u| u.men > 200));
}
