//! B340 fixed under Modern controls (C354): the orders an Enhanced player gives at an enemy's ram.

use super::modern_tests::{duel, men, put, ME};
use super::*;
use l2_net::Quirk;

/// `n` units of swordsmen, and the first of the foe's rams.
fn at_a_ram(n: usize) -> (BattleRunner, Vec<usize>, usize) {
    let mut r = duel(&[(Troop::Swordsmen, 16)], &[(Troop::BatteringRams, 1)]);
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

/// Ablation: `engine` in `group_dests`; each unit keeps its offset from the ram and stops beside it.
#[test]
fn two_units_pointed_at_one_ram_break_it() {
    for verb in [Verb::Move, Verb::AttackMove] {
        assert!(broken(2, verb, true), "{verb:?}");
    }
}
