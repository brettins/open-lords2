//! `BattleMan_Step` (`0x0048F1DD`) and `BattleMan_StateCloseToAttack` (`0x00484BF9`) with an enemy beside the man (#527).

use crate::figure::{Role, State};
use crate::runner::combat::tests_wall::state;
use crate::runner::movement::{of, place};
use crate::runner::*;
use crate::Troop;

fn stand(r: &mut BattleRunner, men: &[(usize, u8, u8)]) {
    for &(i, x, y) in men {
        place(r, i, x, y);
        r.fighters[i].target = (x, y);
        r.fighters[i].just_ordered = false;
    }
}

/// `00480000.c:6489`: `if (other.state != 4)` guards the enemy's opponent, role and exchange, and
/// `BattleUnit_JoinMelee` for his unit [V]. Ablations: `engage` for `engage_stepped`, and `true` for `!fighting`, in `step_at_enemy`.
#[test]
fn a_second_soldier_does_not_turn_the_enemy_from_the_first() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1), (Troop::Macemen, 1)], &[(Troop::Pikemen, 2)]);
    let (first, second, foe) = (of(&r, Troop::Swordsmen), of(&r, Troop::Macemen), of(&r, Troop::Pikemen));
    let comrade = r.fighters.iter().rposition(|f| f.troop == Troop::Pikemen).unwrap();
    stand(&mut r, &[(first, 20, 20), (foe, 21, 20), (second, 23, 20), (comrade, 60, 60)]);
    r.fighters[first].target = (30, 20);
    r.step_one(first);
    let (one, two, him) = (r.fighters[first].sim, r.fighters[second].sim, r.fighters[foe].sim);
    assert_eq!((r.sim.figures[him].opponent, r.sim.figures[him].role), (Some(one), Role::Defending));

    // `BattleUnit_JoinMelee` (`0x0048F079`) skips a human unit [V]
    let unit = r.unit_of(foe);
    r.units.get_mut(unit).human = false;
    r.sim.figures[him].exchange = 3;
    let far = r.fighters[comrade].sim;
    r.sim.figures[far].state = State::Idle;
    place(&mut r, second, 22, 20);
    r.fighters[second].target = (10, 20);
    r.step_one(second);
    assert_eq!((r.sim.figures[two].opponent, r.sim.figures[two].role), (Some(him), Role::Attacking));
    assert_eq!((r.sim.figures[him].opponent, r.sim.figures[him].exchange), (Some(one), 3));
    assert_eq!(state(&r, comrade), State::Idle, "his unit is not called in again");
}

fn archer(target: (u8, u8)) -> (BattleRunner, usize, usize) {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Archers, 1)], &[(Troop::Pikemen, 1), (Troop::Peasants, 1)]);
    let (man, beside, far) = (of(&r, Troop::Archers), of(&r, Troop::Pikemen), of(&r, Troop::Peasants));
    stand(&mut r, &[(man, 20, 20), (beside, 20, 21), (far, target.0, target.1)]);
    let (sim, aim) = (r.fighters[man].sim, r.fighters[far].sim);
    r.sim.figures[sim].state = State::Shooting;
    r.sim.figures[sim].target = Some(aim);
    (r, man, beside)
}

/// `00480000.c:2042-2106` never calls `BattleMan_Step`; the enemy's own step brings him in (`:6476-6498`) [V].
/// Ablation: `enemy_to_meet` above `close_to_attack_tick` in `step_one`.
#[test]
fn an_archer_in_range_shoots_on_until_the_enemy_beside_him_strikes() {
    let (mut r, man, beside) = archer((30, 20));
    for _ in 0..200 {
        r.step_one(man);
        assert_eq!(state(&r, man), State::Shooting);
    }
    assert!(r.sim.cues.loosed(crate::WeaponClass::Bow) + r.sim.cues.closing_loosed(crate::WeaponClass::Bow) > 0);
    r.fighters[beside].target = (20, 10);
    r.step_one(beside);
    assert_eq!((state(&r, man), state(&r, beside)), (State::Melee, State::Melee));
}

/// Out of range (`00480000.c:2036`) and with no target left (`:2003`) he calls `BattleMan_Step`, which looks (`:6416`).
/// Ablations: `enemy_to_meet` out of `step_one`; out of `beside` in `close_to_attack_tick`.
#[test]
fn an_archer_still_closing_or_without_a_target_turns_on_the_enemy_beside_him() {
    let (mut closing, man, _) = archer((60, 20));
    closing.step_one(man);
    assert_eq!(state(&closing, man), State::Melee);

    let (mut done, man, _) = archer((30, 20));
    let sim = done.fighters[man].sim;
    done.sim.figures[sim].target = None;
    done.step_one(man);
    assert_eq!(state(&done, man), State::Melee);
}

/// `BattleMan_Step` (`00480000.c:6498`): the man met waits out his recovery interval before an ordinary blow; the heavy blow
/// (`00490000.c:1829`) does not wait [V] #586. Ablations: `reset_recovery(fb)` in `engage`; `=` for `+=` in `reset_recovery`.
#[test]
fn the_man_met_takes_no_ordinary_blow_until_his_recovery_is_worn_down() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Knights, 1)], &[(Troop::Pikemen, 1)]);
    let (man, foe) = (of(&r, Troop::Knights), of(&r, Troop::Pikemen));
    stand(&mut r, &[(man, 20, 20), (foe, 21, 20)]);
    r.fighters[man].target = (30, 20);
    let (a, b) = (r.fighters[man].sim, r.fighters[foe].sim);
    r.sim.figures[b].recovery_counter = 2;
    r.sim.figures[b].men = 9;
    r.step_one(man);
    let (blow, heavy) = (r.sim.figures[a].stats().attack(0), r.sim.figures[a].stats().heavy_blow);
    let wait = i32::from(r.sim.figures[b].stats().recovery) + 2;
    assert_eq!((r.sim.figures[b].recovery_counter, r.sim.figures[a].recovery_counter), (wait, 0));

    let taken = |r: &BattleRunner| r.sim.figures[b].hits + (9 - r.sim.figures[b].men) * crate::melee::MELEE_HITS_PER_MAN;
    for _ in 0..wait {
        r.sim.duel(b);
        r.sim.duel(a);
        assert_eq!(taken(&r), heavy, "the heavy blow only");
    }
    r.sim.duel(b);
    assert_eq!(taken(&r), heavy + blow);
}

/// `meleeRecovery` is a signed byte (`0x00494E34`, `0x00494C70`) [V] #586. B345; `[D]` a mod's larger
/// interval is counted whole. Ablations: `sum` for `sum as i8`, and `true` for `fits`, in `step_recovery`.
#[test]
fn a_recovery_counter_wraps_at_127_unless_a_mod_asks_for_more() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Peasants, 1)], &[(Troop::Pikemen, 1)]);
    let (a, b) = (r.fighters[of(&r, Troop::Peasants)].sim, r.fighters[of(&r, Troop::Pikemen)].sim);
    r.sim.figures[b].recovery_counter = 120;
    r.sim.engage(a, b);
    assert_eq!(r.sim.figures[b].recovery_counter, -106);
    r.sim.figures[b].recovery_counter = -128;
    r.sim.duel(a);
    assert_eq!(r.sim.figures[b].recovery_counter, 127);

    r.sim.figures[b].stats.recovery = 256;
    r.sim.figures[b].recovery_counter = 0;
    r.sim.figures[b].state = State::Idle;
    r.sim.engage(a, b);
    assert_eq!(r.sim.figures[b].recovery_counter, 256);
}
