//! B340 fixed under Modern controls (C354): the orders an Enhanced player gives at an enemy's ram.

use super::modern_tests::{duel, men, put, states, ME};
use super::*;
use l2_net::Quirk;

/// `n` units of swordsmen, and the first of the foe's rams.
fn at_a_ram(n: usize) -> (BattleRunner, Vec<usize>, usize) {
    at_a_ram_with(n, 0)
}

fn at_a_ram_with(n: usize, foot: u16) -> (BattleRunner, Vec<usize>, usize) {
    let mut r = duel(&[(Troop::Swordsmen, 16)], &[(Troop::BatteringRams, 1), (Troop::Peasants, foot)]);
    for unit in 1..=MAX_UNITS {
        if r.members(unit).first().is_some_and(|&m| r.fighters[m].troop == Troop::Peasants) {
            put(&mut r, unit, 5 + 5 * unit as u8, 72);
        }
    }
    r.ai.quirks.set_reproduced(Quirk::EnginesCannotBeReached, false);
    let ram = r.fighters.iter().position(|f| f.troop == Troop::BatteringRams).unwrap();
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

/// Ablation: `fights_engines_alone` in `engage`, as `false`; the charge takes each man off the ram a frame after he meets it.
#[test]
fn an_attack_move_at_a_ram_breaks_it() {
    for (verb, pointed) in [(Verb::Move, true), (Verb::AttackMove, true), (Verb::AttackMove, false)] {
        assert!(broken(1, verb, pointed), "{verb:?}, pointed {pointed}");
    }
}

/// A ram on its way to the far side, with foot of its own standing far off or with none. Ablation: the engine test in `contact`
/// (the men beside him are sent after the foot), or `incoming > 0` in `melee::tick` (the ram's blow of 0 counts as a hit).
#[test]
fn an_attack_move_at_a_driving_ram_breaks_it() {
    for foot in [0, 16] {
        for verb in [Verb::Move, Verb::AttackMove] {
            let (mut r, units, ram) = at_a_ram_with(1, foot);
            let (at, his) = ((r.fighters[ram].x, r.fighters[ram].y), r.unit_of(ram));
            r.order_unit(his, at.0, 60);
            r.command(ME, &men(&r, &units), verb, at, Some(ram), false).expect("the order is taken");
            for _ in 0..3_000 {
                r.run(1);
                let loose = states(&r, units[0]).contains(&State::Chasing);
                assert!(!(loose && r.is_alive(ram)), "{verb:?}, {foot} foot: sent off the ram at {}", r.tick);
            }
            assert!(!r.is_alive(ram), "{verb:?}, {foot} foot");
        }
    }
}

/// Ablation: `engine` in `group_dests`; each unit keeps its offset from the ram and stops to one side of it.
#[test]
fn two_units_pointed_at_one_ram_break_it() {
    for verb in [Verb::Move, Verb::AttackMove] {
        assert!(broken(2, verb, true), "{verb:?}");
    }
}
