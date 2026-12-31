//! B340 fixed under Modern controls (C354): the orders an Enhanced player gives at an enemy's ram.

use super::movement::of;
use super::modern_tests::{duel, men, put, states, ME};
use super::*;
use l2_net::Quirk;

/// `n` units of swordsmen, and the first of the foe's rams.
fn at_a_ram(n: usize) -> (BattleRunner, Vec<usize>, usize) {
    at_a_ram_with(n, 0)
}

pub(super) fn at_a_ram_with(n: usize, foot: u16) -> (BattleRunner, Vec<usize>, usize) {
    let mut r = duel(&[(Troop::Swordsmen, 16)], &[(Troop::BatteringRams, 1), (Troop::Peasants, foot)]);
    for unit in 1..=MAX_UNITS {
        if r.members(unit).first().is_some_and(|&m| r.fighters[m].troop == Troop::Peasants) {
            put(&mut r, unit, 5 + 5 * unit as u8, 72);
        }
    }
    r.ai.quirks.set_reproduced(Quirk::EnginesCannotBeReached, false);
    let ram = of(&r, Troop::BatteringRams);
    let mut units: Vec<usize> = (1..=MAX_UNITS).filter(|&u| r.units.get(u).owner == ME).collect();
    units.truncate(n);
    assert_eq!(units.len(), n);
    let (x, y) = (r.fighters[ram].x, r.fighters[ram].y);
    for (k, &unit) in units.iter().enumerate() {
        put(&mut r, unit, x - 6 + 8 * k as u8, y + 8);
    }
    (r, units, ram)
}

fn broken(n: usize, verb: Verb, pointed: bool) -> bool {
    let (mut r, units, ram) = at_a_ram(n);
    let at = (r.fighters[ram].x, r.fighters[ram].y);
    r.command(ME, &men(&r, &units), verb, at, pointed.then_some(ram), false).expect("the order is taken");
    r.run(6_000);
    !r.is_alive(ram)
}

/// Ablation: `no_entry` for `no_entry_for` in `enter_cell`.
#[test]
fn an_attack_move_at_a_ram_breaks_it() {
    for (verb, pointed) in [(Verb::Move, true), (Verb::AttackMove, true), (Verb::AttackMove, false)] {
        assert!(broken(1, verb, pointed), "{verb:?}, pointed {pointed}");
    }
}

/// A ram on its way to the far side, with foot of its own standing far off or with none; the ram destroyed, no man chases for
/// 100 frames (C379). Ablations: `destroyed_an_engine` as `false`; the engine test in `contact`
/// or `fights_engines_alone` in `engage`, as `false` (the men beside him are sent after the foot), or `incoming > 0` in `melee::tick` (the ram's blow of 0 counts as a hit).
#[test]
fn an_attack_move_at_a_driving_ram_breaks_it() {
    for foot in [0, 16] {
        for verb in [Verb::Move, Verb::AttackMove] {
            let (mut r, units, ram) = at_a_ram_with(1, foot);
            let (at, his) = ((r.fighters[ram].x, r.fighters[ram].y), r.unit_of(ram));
            r.order_unit(his, at.0, 60);
            r.command(ME, &men(&r, &units), verb, at, Some(ram), false).expect("the order is taken");
            let mut gone = 0;
            for _ in 0..3_000 {
                r.run(1);
                let loose = states(&r, units[0]).contains(&State::Chasing);
                gone += u32::from(!r.is_alive(ram));
                // Later his foot walk up, and a fight with a man does end in a chase.
                assert!(!(loose && gone < 100), "{verb:?}, {foot} foot: sent off at {}, ram gone for {gone}", r.tick);
            }
            assert!(!r.is_alive(ram), "{verb:?}, {foot} foot");
        }
    }
}

/// [I] ours, C437: both units are sent to the ram's cell. `group_dests`' own line: `an_enemy_pointed_at_is_everyones_place`.
#[test]
fn two_units_pointed_at_one_ram_break_it() {
    for verb in [Verb::Move, Verb::AttackMove] {
        assert!(broken(2, verb, true), "{verb:?}");
    }
}

/// C352: one man is at the ram, the rest have ended their chase beside a living enemy.
/// Ablations: the `fights_an_engine` filter out of `stood_near_an_enemy`; `carry_on` after the charge in `engage`.
#[test]
fn a_man_at_a_ram_does_not_keep_the_rest_from_charging() {
    let (mut r, units, ram) = at_a_ram_with(1, 16);
    let mine = units[0];
    let foot = (0..r.fighters.len()).find(|&i| r.fighters[i].troop == Troop::Peasants).unwrap();
    let (unit, (x, y)) = (r.unit_of(foot), (r.units.get(mine).x as u8, r.units.get(mine).y as u8));
    put(&mut r, unit, x, y + 5);
    let m = r.members(mine);
    for &i in &m {
        let sim = r.fighters[i].sim;
        r.sim.figures[sim].state = State::Standing;
    }
    let (a, b) = (r.fighters[m[0]].sim, r.fighters[ram].sim);
    r.sim.engage(a, b);
    r.units.get_mut(mine).halted = true;
    r.engage(mine);
    assert!(states(&r, mine).contains(&State::Chasing));
    assert_eq!(r.sim.figures[a].state, State::Melee, "and he goes on");
}

/// `nearest_enemy_unit` takes three engines for an enemy unit. Ablation: `foes` as `true` in `engage`.
#[test]
fn a_unit_sent_at_three_rams_with_no_men_goes_on_to_them() {
    let mut r = duel(&[(Troop::Swordsmen, 8)], &[(Troop::BatteringRams, 3)]);
    r.ai.quirks.set_reproduced(Quirk::EnginesCannotBeReached, false);
    let mine = r.unit_of(of(&r, Troop::Swordsmen));
    let rams: Vec<usize> = (0..r.fighters.len()).filter(|&i| r.fighters[i].troop == Troop::BatteringRams).collect();
    let his = r.unit_of(rams[0]);
    for &i in &rams {
        let sim = r.fighters[i].sim;
        r.sim.figures[sim].unit = his as u16;
    }
    assert!(r.members(his).len() >= 3);
    let at = (r.fighters[rams[0]].x, r.fighters[rams[0]].y);
    put(&mut r, mine, at.0, at.1 + 14);
    r.command(ME, &men(&r, &[mine]), Verb::AttackMove, at, None, false).expect("the order is taken");
    r.run(6_000);
    assert!(!r.is_alive(rams[0]));
}
