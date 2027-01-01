//! #442: a Modern unit ordered to attack the castle keeps at its wall; one only told to move turns to an
//! enemy beside it. Each test names the line whose removal turns it red.

use super::combat::tests_wall::{state, wall};
use super::modern_tests::*;
use super::*;
use crate::siege::*;
use crate::Resume;

const WALL: (u8, u8) = (21, 39);
const PAST_IT: (u8, u8) = (21, 30);

/// Four of our swordsmen at (20..=23, 40) under a long wall at y = 39, and pikemen well away.
fn at_the_wall() -> (BattleRunner, usize, usize) {
    let mut r = duel(&[(Troop::Swordsmen, 4)], &[(Troop::Pikemen, 4)]);
    r.siege.is_siege = true;
    let (mine, foe) = (unit_of_troop(&r, Troop::Swordsmen), unit_of_troop(&r, Troop::Pikemen));
    for x in 5..40 {
        wall(&mut r, x, 39);
    }
    put(&mut r, mine, 20, 40);
    put(&mut r, foe, 60, 70);
    r.units.get_mut(mine).side = SIDE_B;
    for m in r.members(mine) {
        r.fighters[m].side = SIDE_B;
    }
    (r, mine, foe)
}

/// The first man, hitting the wall under `verb` to `at`, with a pikeman put beside him.
fn man_with_an_enemy_beside_him(verb: Option<(Verb, (u8, u8))>) -> (BattleRunner, usize, usize) {
    let (mut r, mine, foe) = at_the_wall();
    match verb {
        Some((verb, at)) => assert!(r.command(ME, &men(&r, &[mine]), verb, at, None, false).is_some()),
        None => r.order_unit(mine, PAST_IT.0, PAST_IT.1),
    }
    let man = r.members(mine)[0];
    r.fighters[man].target = PAST_IT;
    let sim = r.fighters[man].sim;
    r.sim.figures[sim].state = State::AttackingWall(Resume::Idle);
    let enemy = r.members(foe)[0];
    let x = r.fighters[man].x;
    crate::runner::movement::place(&mut r, enemy, x as _, 41);
    (r, man, mine)
}

/// Ablate `!self.attacks_castle(unit)` and the man sent at the wall turns; ablate `adjacent_enemy` and he
/// leaves the wall for nobody; ablate `plays` and the Classic man turns, whom `0x00483A88` keeps at it.
#[test]
fn a_modern_man_turns_from_a_wall_in_his_way_and_not_from_one_he_was_sent_at() {
    for (order, turns) in [
        (Some((Verb::Move, WALL)), false),
        (Some((Verb::AttackMove, WALL)), false),
        (Some((Verb::Move, PAST_IT)), true),
        (Some((Verb::AttackMove, PAST_IT)), true),
        (None, false),
    ] {
        let (mut r, man, _) = man_with_an_enemy_beside_him(order);
        r.step_one(man);
        assert_eq!(state(&r, man) == State::Melee, turns, "{order:?}");
        assert_eq!(matches!(state(&r, man), State::AttackingWall(_)), !turns, "{order:?}");
    }
}

/// With nobody beside him the man told to move hits the wall in his way, as in Classic.
/// Ablate `self.adjacent_enemy(i, true).is_some()`.
#[test]
fn a_modern_man_told_to_move_hits_the_wall_in_his_way_while_no_enemy_is_beside_him() {
    let (mut r, mine, _) = at_the_wall();
    r.command(ME, &men(&r, &[mine]), Verb::Move, PAST_IT, None, false);
    let man = r.members(mine)[0];
    let sim = r.fighters[man].sim;
    r.sim.figures[sim].state = State::AttackingWall(Resume::Idle);
    let before = r.siege.gate_hits;
    r.step_one(man);
    assert_eq!(r.siege.gate_hits, before + 1);
}

/// Attack-move charges an enemy unit near it on the way, and not once it is at the castle it was sent at.
/// Ablate `at_castle` from `near`, and from `hit`: the unit leaves the wall.
#[test]
fn an_attack_move_at_the_castle_leaves_the_wall_only_for_a_fight() {
    for (at, hit, charges) in [(WALL, false, false), (WALL, true, false), (PAST_IT, false, true)] {
        let (mut r, mine, foe) = at_the_wall();
        put(&mut r, foe, 20, 45);
        r.command(ME, &men(&r, &[mine]), Verb::AttackMove, at, None, false);
        for m in r.members(mine) {
            let sim = r.fighters[m].sim;
            r.sim.figures[sim].state = State::AttackingWall(Resume::Idle);
        }
        if hit {
            let u = r.units.get_mut(mine);
            (u.hit_memory, u.last_attacker) = (50, foe as _);
        }
        r.modern_sweep();
        assert_eq!(states(&r, mine).contains(&State::Chasing), charges, "{at:?}, hit {hit}");
    }
    let (mut r, mine, foe) = at_the_wall();
    put(&mut r, foe, 20, 45);
    r.command(ME, &men(&r, &[mine]), Verb::AttackMove, WALL, None, false);
    let sim = r.fighters[r.members(mine)[0]].sim;
    r.sim.figures[sim].state = State::AttackingWall(Resume::Idle);
    r.units.get_mut(mine).in_melee = true;
    r.modern_sweep();
    assert!(states(&r, mine).iter().all(|&s| s == State::Chasing), "his unit is in a fight");
}

/// Ablate any flag or surface in `is_castle`: a unit is only told to move. The drawbridge's is in `two_rams_sent_at_the_drawbridge_do_not_block_each_other`.
#[test]
fn every_unit_of_a_group_sent_at_any_part_of_a_castle_is_sent_at_the_castle() {
    for (surface, flags, castle) in [
        (SURFACE_WALL, FLAG_WALL, true),
        (SURFACE_RAMPART_WALK, 0, true),
        (SURFACE_KEEP, 0, true),
        (SURFACE_BAILEY, FLAG_KEEP, true),
        // C463: no man can hit it, so men are not sent at it.
        (SURFACE_DRAWBRIDGE, FLAG_DRAWBRIDGE, false),
        (SURFACE_BAILEY, 0, false),
    ] {
        let mut r = duel(&[(Troop::Swordsmen, 4), (Troop::Macemen, 4)], &[(Troop::Pikemen, 4)]);
        r.siege.is_siege = true;
        let units = [unit_of_troop(&r, Troop::Swordsmen), unit_of_troop(&r, Troop::Macemen)];
        for (u, x) in units.into_iter().zip([20, 40]) {
            put(&mut r, u, x, 50);
            r.units.get_mut(u).side = SIDE_B;
        }
        let c = 30 * DIM + 30;
        r.field.cells[c].surface = surface;
        r.field.cells[c].flags |= flags;
        r.sync_cell(c);
        r.command(ME, &men(&r, &units), Verb::Move, (30, 30), None, false);
        for u in units {
            assert_eq!(r.attacks_castle(u), castle, "surface {surface}");
        }
    }
}

/// Bows sent at the castle still shoot an enemy in range. Ablate `!missile` in `at_castle`.
#[test]
fn bows_sent_at_the_castle_still_shoot() {
    let mut r = duel(&[(Troop::Archers, 4)], &[(Troop::Peasants, 4)]);
    r.siege.is_siege = true;
    let (mine, foe) = (unit_of_troop(&r, Troop::Archers), unit_of_troop(&r, Troop::Peasants));
    put(&mut r, mine, 20, 40);
    put(&mut r, foe, 27, 40);
    wall(&mut r, 20, 39);
    r.units.get_mut(mine).side = SIDE_B;
    r.command(ME, &men(&r, &[mine]), Verb::AttackMove, (20, 39), None, false);
    let sim = r.fighters[r.members(mine)[0]].sim;
    r.sim.figures[sim].state = State::AttackingWall(Resume::Idle);
    r.modern_sweep();
    assert!(states(&r, mine).contains(&State::Shooting));
}

/// A duel can start one level up or down (`Cell_TryEnter`, `0x00490A44`) `[V]`, where a walking man notices nobody (#498). Ablations: `!self.touches_opponent(m)`; `is_alive` in `touches_opponent`.
#[test]
fn a_man_in_a_duel_across_a_level_is_left_to_it_and_not_sent_to_the_flag() {
    for (x, dead, sent) in [(21, false, false), (21, true, true), (23, false, true)] {
        let (mut r, mine, foe) = at_the_wall();
        let flag = (20u8, 60u8);
        r.field.cells[flag.1 as usize * DIM + flag.0 as usize].flags |= FLAG_KEEP;
        r.command(ME, &men(&r, &[mine]), Verb::Move, flag, None, false);
        let (man, enemy) = (r.members(mine)[0], r.members(foe)[0]);
        for m in r.members(mine).into_iter().skip(1) {
            crate::runner::movement::place(&mut r, m, 5 + m as u8, 5);
        }
        crate::runner::movement::place(&mut r, man, 20, 50);
        crate::runner::movement::place(&mut r, enemy, x, 50);
        r.field.cells[50 * DIM + x as usize].elevation = 1;
        r.sim.engage(r.fighters[man].sim, r.fighters[enemy].sim);
        if dead {
            r.sim.figures[r.fighters[enemy].sim].state = State::Dead;
        }
        r.tick = 0;
        r.keep_men_on_the_flag();
        assert_eq!(state(&r, man) != State::Melee, sent, "enemy at x = {x}, dead {dead}");
    }
}
