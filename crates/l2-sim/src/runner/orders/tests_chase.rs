//! `BattleMan_StateMelee` (`0x004831D8`) and `BattleMan_StateChase` (`0x00483E55`):
//! the duel's survivor pursues, and the pursuit ends with its target.

use crate::battle::Battle;
use crate::figure::{Role, State, SIDE_A, SIDE_B};
use crate::runner::*;
use crate::melee;
use crate::Troop;

fn duel() -> Battle {
    let mut bt = Battle::new();
    bt.add(Troop::Macemen, SIDE_A, 1).unwrap();
    bt.add(Troop::Peasants, SIDE_B, 1).unwrap();
    bt.engage(0, 1);
    bt
}

/// Melee_Tick 0x00494908 (00490000.c:1817-1825) tests and kills only the man whose tick it is;
/// the survivor reaches state 8 on his own tick (0x004831D8 :1390).
/// Ablation: `other.take_hits_from(heavy, idx)` for the heavy blow in `melee.rs` fails this.
#[test]
fn a_duel_is_lost_on_the_loser_s_own_tick() {
    let mut bt = duel();
    bt.figures[1].hits = bt.figures[1].hits_per_casualty - 1;
    bt.figures[0].recovery_counter = 50;
    melee::tick(&mut bt.figures, 0);
    assert!(bt.figures[1].is_alive(), "the heavy blow waits for the peasant's own tick");
    melee::tick(&mut bt.figures, 1);
    assert_eq!(bt.figures[1].state, State::Dead);
    assert_eq!(bt.figures[0].state, State::Melee, "not written inside the victim's tick");
    melee::tick(&mut bt.figures, 0);
    assert_eq!(bt.figures[0].state, State::Chasing);
}

/// 00490000.c:1795-1799 has no else: a man's own tick does not step his recovery down.
/// Ablation: restoring `else { me.recovery_counter -= 1 }` in `melee.rs` fails this.
#[test]
fn only_the_attacker_wears_down_recovery() {
    let mut bt = duel();
    bt.figures[1].recovery_counter = 5;
    melee::tick(&mut bt.figures, 1);
    assert_eq!(bt.figures[1].recovery_counter, 5);
}

/// `00480000.c:1387-1401`: opponent dead → `state = 8`.
/// Ablation: `melee.rs`'s prologue `State::Chasing` back to `State::Idle` fails this.
#[test]
fn the_survivor_of_a_duel_goes_on_to_pursue() {
    let mut bt = Battle::new();
    bt.add(Troop::Knights, SIDE_A, 1).unwrap();
    bt.add(Troop::Peasants, SIDE_B, 1).unwrap();
    bt.engage(0, 1);
    bt.run(2000);
    let (dead, alive) = if bt.figures[0].is_alive() { (1, 0) } else { (0, 1) };
    assert_eq!(bt.figures[dead].state, State::Dead);
    assert_eq!(bt.figures[alive].state, State::Chasing, "state 8, not 5");
}

/// `00480000.c:1668-1673`: `if (target.state == 2) target = 0; if (target == 0)
/// {Anim_Stand(); state = 5;}` — a dead target is not re-chosen.
/// Ablation: re-choosing on a dead target (the old `!alive` arm) fails this.
#[test]
fn a_chase_ends_when_its_target_dies() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 2)]);
    let me = (0..r.fighters.len()).find(|&i| r.fighters[i].troop == Troop::Swordsmen).unwrap();
    let foes: Vec<usize> =
        (0..r.fighters.len()).filter(|&i| r.fighters[i].troop == Troop::Pikemen).collect();
    let (sim, dead) = (r.fighters[me].sim, r.fighters[foes[0]].sim);
    r.sim.figures[dead].state = State::Dead;
    r.sim.figures[sim].state = State::Chasing;
    r.sim.figures[sim].target = Some(dead);
    r.retarget(me);
    assert_eq!(r.sim.figures[sim].state, State::Standing);
    assert_eq!(r.sim.figures[sim].target, None);
}

/// B277 (#23): fixed, a target in state 2 is re-chosen. Ablation: the `state != State::Dead` filter in `retarget`.
#[test]
fn a_fixed_chase_goes_on_to_the_next_enemy() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 2)]);
    r.ai.quirks.set_reproduced(l2_net::Quirk::MopUpSoldierStopsAfterKill, false);
    let me = (0..r.fighters.len()).find(|&i| r.fighters[i].troop == Troop::Swordsmen).unwrap();
    let foes: Vec<usize> =
        (0..r.fighters.len()).filter(|&i| r.fighters[i].troop == Troop::Pikemen).collect();
    let (sim, dead, alive) = (r.fighters[me].sim, r.fighters[foes[0]].sim, r.fighters[foes[1]].sim);
    r.sim.figures[dead].state = State::Dead;
    r.sim.figures[sim].state = State::Chasing;
    r.sim.figures[sim].target = Some(dead);
    assert!(!r.retarget(me), "he did not stand");
    assert_eq!(r.sim.figures[sim].state, State::Chasing);
    assert_eq!(r.sim.figures[sim].target, Some(alive));
}

/// `BattleUnit_JoinMelee` (`0x0048F079`, `00480000.c:6340`): `withdrawing = 0`.
/// Ablation: delete that line in `combat/melee.rs`.
#[test]
fn contact_calls_off_a_withdrawal() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 1)]);
    let i = (0..r.fighters.len()).find(|&i| r.fighters[i].troop == Troop::Pikemen).unwrap();
    let unit = r.unit_of(i);
    r.units.get_mut(unit).human = false;
    r.units.get_mut(unit).withdrawing = true;
    r.join_melee(unit);
    assert!(!r.units.get(unit).withdrawing);
}

fn chase(r: &mut BattleRunner, troop: Troop) -> (usize, usize) {
    let me = (0..r.fighters.len()).find(|&i| r.fighters[i].troop == troop).unwrap();
    let sim = r.fighters[me].sim;
    r.sim.figures[sim].state = State::Chasing;
    (me, sim)
}

/// 00480000.c:1658 `if (6 < troopType) state = 0xb;`. Ablation: drop the is_siege arm.
#[test]
fn a_siege_engine_does_not_chase() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Catapults, 1)], &[(Troop::Pikemen, 1)]);
    let (me, sim) = chase(&mut r, Troop::Catapults);
    r.retarget(me);
    assert_ne!(r.sim.figures[sim].state, State::Chasing);
}

/// 00480000.c:1661 `target.owner == 0` re-chooses. Ablation: test `target.is_none()` only.
#[test]
fn an_ownerless_target_is_chosen_again() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 2)]);
    let (me, sim) = chase(&mut r, Troop::Swordsmen);
    let foes: Vec<usize> =
        (0..r.fighters.len()).filter(|&i| r.fighters[i].troop == Troop::Pikemen).map(|i| r.fighters[i].sim).collect();
    r.sim.figures[foes[0]].owner = 0;
    r.sim.figures[sim].target = Some(foes[0]);
    assert!(!r.retarget(me));
    assert_eq!(r.sim.figures[sim].target, Some(foes[1]));
}

/// 00480000.c:1667-1669 puts a man with no living target in state 5 and writes no tgX/tgY; `BattleMan_StateIdle`
/// (`0x004832EA`) never steps (#497). Ablation: the `State::Standing` arm out of `step_one`.
#[test]
fn a_man_whose_chase_is_over_stands_where_he_is() {
    for routed in [false, true] {
        let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 1)]);
        let (me, sim) = chase(&mut r, Troop::Swordsmen);
        let foe = (0..r.fighters.len()).find(|&i| r.fighters[i].troop == Troop::Pikemen).unwrap();
        r.sim.figures[r.fighters[foe].sim].state = State::Dead;
        r.sim.figures[sim].target = Some(r.fighters[foe].sim);
        let (x, y) = (r.fighters[me].x, r.fighters[me].y);
        r.fighters[me].target = (40, 40);
        if routed {
            r.fighters[me].path = vec![Pos::new(x + 2, y), Pos::new(x + 1, y)];
        }
        for _ in 0..200 {
            r.step_one(me);
            assert_eq!((r.fighters[me].x, r.fighters[me].y), (x, y), "routed: {routed}");
        }
        assert_eq!((r.sim.figures[sim].state, r.fighters[me].target), (State::Standing, (40, 40)));
    }
}

/// Ablation: `12 => State::Standing` out of `state_of`.
#[test]
fn a_saved_battle_keeps_a_man_whose_chase_is_over() {
    use l2_net::{Canonical, Decode, Encode, Reader};
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 1)]);
    let (_, sim) = chase(&mut r, Troop::Swordsmen);
    r.sim.figures[sim].state = State::Standing;
    let mut out = Canonical::recording();
    r.encode(&mut out);
    let bytes = out.finish().bytes.expect("a recording encoder keeps its bytes");
    let back = BattleRunner::decode(&mut Reader::new(&bytes)).expect("our own bytes");
    assert_eq!(back.sim.figures[sim].state, State::Standing);
}

/// State 5 looks for no enemy; the enemy's own step brings him in (`BattleMan_Step` `0x0048F1DD`, `00480000.c:6476-6498`).
/// Ablation: move the `State::Standing` arm below the `adjacent_enemy` block in `step_one`.
#[test]
fn a_man_whose_chase_is_over_waits_for_the_enemy_to_strike() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 1)]);
    let (me, sim) = chase(&mut r, Troop::Swordsmen);
    let foe = (0..r.fighters.len()).find(|&i| r.fighters[i].troop == Troop::Pikemen).unwrap();
    crate::runner::movement::place(&mut r, me, 20, 20);
    crate::runner::movement::place(&mut r, foe, 20, 21);
    r.sim.figures[sim].state = State::Standing;
    for _ in 0..50 {
        r.step_one(me);
        assert_eq!(r.sim.figures[sim].state, State::Standing);
    }
    r.fighters[foe].target = (20, 20);
    r.step_one(foe);
    assert_eq!(r.sim.figures[sim].state, State::Melee);
}

/// `BattleMan_FireMissile` from state 5 (`0x004832EA`). Ablation: `fire_tick` out of `step_one`'s `Standing` arm.
#[test]
fn an_archer_whose_chase_is_over_shoots() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Archers, 1)], &[(Troop::Pikemen, 1)]);
    let (me, sim) = chase(&mut r, Troop::Archers);
    let foe = (0..r.fighters.len()).find(|&i| r.fighters[i].troop == Troop::Pikemen).unwrap();
    crate::runner::movement::place(&mut r, me, 20, 20);
    crate::runner::movement::place(&mut r, foe, 20, 26);
    r.sim.figures[sim].state = State::Standing;
    r.fighters[me].target = (40, 40);
    let shot = (0..400).any(|_| {
        r.step_one(me);
        r.sim.figures[sim].firing != 0
    });
    assert!(shot);
    assert_eq!((r.fighters[me].x, r.fighters[me].y), (20, 20));
}

/// Formation_SendFigure 0x00489B8D (00480000.c:3884-3887) has no state-4 guard.
/// Ablation: `if state == State::Melee { return; }` in send_figure fails this.
#[test]
fn an_order_reaches_a_man_in_melee() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 1)]);
    let me = (0..r.fighters.len()).find(|&i| r.fighters[i].troop == Troop::Swordsmen).unwrap();
    let sim = r.fighters[me].sim;
    r.sim.figures[sim].state = State::Melee;
    let unit = r.unit_of(me);
    r.send_figure(unit, me, 10, 10, false);
    assert_eq!(r.sim.figures[sim].state, State::Idle);
    assert_eq!(r.fighters[me].target, (10, 10));
}

/// BattleMan_StateMelee 0x004831D8 (00480000.c:1395) runs Melee_Tick in the man's own step.
/// Ablation: dropping `self.sim.duel(sim)` from step_one fails this.
#[test]
fn a_man_dies_in_melee_on_his_own_step() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 1)]);
    let find = |r: &BattleRunner, t| (0..r.fighters.len()).find(|&i| r.fighters[i].troop == t).unwrap();
    let (me, foe) = (find(&r, Troop::Pikemen), find(&r, Troop::Swordsmen));
    let (sim, fsim) = (r.fighters[me].sim, r.fighters[foe].sim);
    r.sim.engage(fsim, sim);
    let f = &mut r.sim.figures[sim];
    f.men = 1;
    f.hits = f.hits_per_casualty - 1;
    f.recovery_counter = 0;
    r.step_one(me);
    assert_eq!(r.sim.figures[sim].state, State::Dead);
}

/// 00490000.c:1834-1842: the exchange ends with a swap only when other.opponent == cur.
/// Ablation: the old unconditional swap in `melee.rs` fails this.
#[test]
fn a_third_man_s_exchange_resets_without_a_swap() {
    let mut bt = duel();
    bt.add(Troop::Swordsmen, SIDE_A, 1).unwrap();
    let c = &mut bt.figures[2];
    c.state = State::Melee;
    c.opponent = Some(1);
    c.role = Role::Attacking;
    c.exchange = 1;
    melee::tick(&mut bt.figures, 2);
    assert_eq!(bt.figures[2].role, Role::Attacking);
    assert_eq!(bt.figures[2].exchange, bt.figures[2].stats().exchange as i32);
    assert_eq!(bt.figures[1].role, Role::Defending);
}

/// 00490000.c:1791: `if (scan == cur && other.role == 1) cur.role = 2`.
/// Ablation: removing the demotion in `melee.rs` fails this.
#[test]
fn of_two_attackers_the_one_whose_tick_it_is_gives_way() {
    let mut bt = duel();
    bt.figures[1].role = Role::Attacking;
    bt.figures[0].recovery_counter = 5;
    melee::tick(&mut bt.figures, 1);
    assert_eq!(bt.figures[1].role, Role::Defending);
    assert_eq!(bt.figures[0].recovery_counter, 5, "a defender does not wear the other down");
}

/// `Formation_SendFigure` (`00480000.c:3910-3917`): the *unit's destination* at 1 to 3 high sends a catapult to state 12.
/// Ablation: read the slot's elevation in `send_figure`, not the destination's. (#19, #378)
#[test]
fn a_catapult_sent_at_a_rampart_cell_takes_the_cell_as_its_aim() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Catapults, 1)]);
    let me = (0..r.fighters.len()).find(|&i| r.fighters[i].troop == Troop::Catapults).unwrap();
    let sim = r.fighters[me].sim;
    r.sim.figures[sim].owner_is_human = false;
    let unit = r.unit_of(me);
    r.field.cells[10 * DIM + 10].elevation = 2;
    r.units.get_mut(unit).target_x = 10;
    r.units.get_mut(unit).target_y = 10;
    r.send_figure(unit, me, 12, 11, false);
    assert_eq!(r.sim.figures[sim].state, State::EngineFire);
    assert_eq!(r.fighters[me].target, (r.fighters[me].x, r.fighters[me].y));
    assert_eq!(r.units.get(unit).aim, (12, 11), "the slot the call was given");
    assert_eq!(r.fighters[me].tg2, (0, 0));
    r.units.get_mut(unit).target_x = 20;
    r.send_figure(unit, me, 12, 11, false);
    assert_eq!(r.sim.figures[sim].state, State::Idle, "level destination: it walks, whatever the slot's height");
    assert_eq!(r.fighters[me].target, (12, 11));
}
