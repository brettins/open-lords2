//! C453, B381: Retreat leaves the field as it stands, in place of `Battle_GiveUp`'s sum (`0x0043BE65`).

use crate::fight::fighting;
use crate::seats::{assets, two_worlds};
use l2_game::battlefield::{BattleOp, Mode};
use l2_game::net::NetGame;
use l2_game::{command as cmd, turn};
use l2_kingdom::tables::Tables;
use l2_net::{state_hash, PlayerSlot, Quirk, Simulation, Tick};
use l2_sim::{SIDE_A, SIDE_B};

fn order(sim: &mut NetGame, slot: PlayerSlot, op: BattleOp) {
    sim.game.apply(slot, &cmd::BattleOrder { op }.into());
}

/// The battle alone at one machine for the defender, the attacker a computer lord's: two people's battle is its attacker's to leave.
fn alone_defending(sim: &mut NetGame) {
    let b = sim.game.battle.as_deref().unwrap();
    let (a, d) = (b.attacker, b.defender);
    let units = &mut sim.game.kingdom.campaign.units;
    units.get_mut(a).unwrap().owner_is_human = false;
    let realm = units.get(d).unwrap().owner;
    sim.game.seats.retain(|&(_, r)| r == realm);
    sim.game.player = realm;
}

/// 300 men on 300. Retreat is pressed after `ticks`, the presser's figures first cut to `men`.
fn left(sim: &mut NetGame, ticks: u32, men: Option<i8>) -> (PlayerSlot, l2_sim::Side) {
    let b = sim.game.battle.as_deref().unwrap();
    let attacker = sim.game.kingdom.campaign.units.get(b.attacker).unwrap().owner;
    let seats = sim.game.seats.clone();
    let (slot, side) = match seats.iter().find(|&&(_, r)| r == attacker) {
        Some(&(slot, _)) => (slot, SIDE_B),
        None => (seats[0].0, SIDE_A),
    };
    if ticks > 0 {
        order(sim, slot, BattleOp::Pause);
        (0..ticks).for_each(|t| sim.step(Tick(10_000 + t), &[]));
    }
    if let Some(men) = men {
        let r = &mut sim.game.battle.as_deref_mut().unwrap().runner;
        for f in r.fighters.iter().filter(|f| f.side == side) {
            r.sim.figures[f.sim].men = men as _;
        }
    }
    order(sim, slot, BattleOp::Retreat);
    (slot, side)
}

/// The attacker's men and the defender's after the report, and that no second battle follows. `lost`: *Retreating army lost.* is posted.
fn settle(sim: &mut NetGame, slot: PlayerSlot, lost: bool) -> (Option<i32>, Option<i32>) {
    let b = sim.game.battle.as_deref().unwrap();
    assert!(!b.autocalc && !b.paused && b.mode == Mode::Outcome, "the banner stands");
    let (a, d) = (b.attacker, b.defender);
    // An army that came by a march or a levy has this; `script::army` leaves it out, and would step aside.
    [a, d].map(|u| sim.game.kingdom.campaign.units.get_mut(u).unwrap().player_driven = true);
    order(sim, slot, BattleOp::SkipOutcome);
    sim.game.apply(slot, &cmd::FinishBattle {}.into());
    assert!(turn::pending_report(&sim.game).is_some());
    assert_eq!(sim.game.messages.bring_forward(0x120), lost);
    sim.game.apply(slot, &cmd::DismissReport {}.into());
    assert!(sim.game.kingdom.campaign.units.get(a).is_none_or(|u| u.path.is_empty()), "the winner's march led onto the other army");
    let men = [a, d].map(|u| sim.game.kingdom.campaign.units.get(u).map(|u| u.men)).into();
    for t in 0..400 {
        sim.step(Tick(20_000 + t), &[]);
        assert!(turn::pending_question(&sim.game).is_none(), "the same two armies fight again at once");
    }
    men
}

/// Ablations: `live.give_up` in `BattleOrder::run`; its `side_owner` test; `withdrawal` in `resolve_battle`; `w.path.clear()` in `return_to_campaign`.
#[test]
fn half_of_a_retreating_army_gets_away_alike_on_both_machines() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    for defends in [false, true] {
        for ticks in [0, 40, 900] {
            let (a, b) = two_worlds(&mut assets);
            let [(one, side), (two, _)] = [a, b].map(|world| {
                let mut sim = fighting(world, 1, 2);
                if defends {
                    alone_defending(&mut sim);
                }
                let (slot, side) = left(&mut sim, ticks, None);
                let b = sim.game.battle.as_deref().unwrap();
                let men = [SIDE_B, SIDE_A].map(|s| b.runner.men_of_side(s) as i32);
                assert_eq!(b.conclusion.map(|c| c.winner), Some(if side == SIDE_A { SIDE_B } else { SIDE_A }));
                let (a, d) = settle(&mut sim, slot, false);
                let (lost, won) = if side == SIDE_B { (0, 1) } else { (1, 0) };
                assert_eq!([a, d][lost], Some(men[lost] / 2), "{defends} {ticks}");
                assert_eq!([a, d][won], Some(men[won]), "{defends} {ticks}");
                (state_hash(&sim), side)
            });
            assert_eq!(one, two, "two machines, one end, side {side}");
        }
    }
}

/// `Battle_ReturnToCampaign` (`0x004AB383`, `004a0000.c:4793-4795`) [V]. Ablations: the `0x120` record in `turn::record`; `WITHDRAWAL_SURVIVAL_MEN`.
#[test]
fn under_fifty_left_the_army_is_gone_and_its_lord_is_told() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    let mut sim = fighting(two_worlds(&mut assets).0, 1, 2);
    let (slot, _) = left(&mut sim, 40, Some(2));
    sim.game.player = 1;
    let (a, d) = settle(&mut sim, slot, true);
    assert!(a.is_none() && d.is_some_and(|m| m > 200), "{a:?} {d:?}");
}

/// [D] A save made under the banner keeps the retreat. Ablation: the `conclusion` test in `save::resume`.
#[test]
fn a_reload_under_the_banner_does_not_undo_the_retreat() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    let dir = std::env::temp_dir().join(format!("l2-c453-{}", std::process::id()));
    let _saves = l2_game::saves::scoped_dir(&dir);
    let mut sim = fighting(two_worlds(&mut assets).0, 1, 2);
    let seats = sim.game.seats.clone();
    let (slot, _) = left(&mut sim, 40, None);
    l2_game::saves::write("banner", &sim.game).expect("the test's own directory");
    let mut back = NetGame::new(l2_game::saves::read("banner", Tables::DEFAULT).expect("our own bytes"));
    back.game.seats = seats;
    let b = back.game.battle.as_deref_mut().unwrap();
    assert_eq!(b.runner.conclusion(), b.conclusion);
    b.paused = false;
    let (a, d) = settle(&mut back, slot, false);
    assert!(a.is_some_and(|m| m <= 150) && d.is_some_and(|m| m > 150), "{a:?} {d:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Ablation: `is_fixed(Quirk::GivingUpIgnoresTheBattle)` at the Retreat.
#[test]
fn with_the_bug_kept_a_retreat_is_the_sum() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    let mut sim = fighting(two_worlds(&mut assets).0, 1, 2);
    sim.game.kingdom.options.quirks.set_reproduced(Quirk::GivingUpIgnoresTheBattle, true);
    left(&mut sim, 40, None);
    let b = sim.game.battle.as_deref().unwrap();
    assert!(b.autocalc && b.conclusion.is_none());
}
