//! C459: who in a Modern bow unit keeps his place, and who still forms up or walks on. Each test names the line whose removal turns it red.

use super::modern_attack_tests::*;
use super::modern_tests::*;
use super::*;
use l2_net::Quirk;

/// Ablation: the `marks_cells` loop in `shooting_place`.
#[test]
fn archers_go_round_their_own_ram_or_shoot_from_where_they_are() {
    let mut r = duel(&[(Troop::Archers, 4), (Troop::BatteringRams, 1)], &[(Troop::Peasants, 1), (Troop::Swordsmen, 1)]);
    let [mine, ram, far, near] = [Troop::Archers, Troop::BatteringRams, Troop::Peasants, Troop::Swordsmen].map(|t| unit_of_troop(&r, t));
    for (unit, x, y) in [(mine, 20, 40), (ram, 27, 40), (far, 60, 40), (near, 30, 44)] {
        put(&mut r, unit, x, y);
        r.units.get_mut(unit).halted = unit == far || unit == near;
    }
    for y in (0..DIM).filter(|&y| y != 40) {
        r.field.cells[y * DIM + 26].flags |= crate::terrain::flag::IMPASSABLE;
    }
    r.rebuild_blocked();
    let (pick, other) = (r.members(far)[0], r.fighters[r.members(near)[0]].sim);
    let (man, swordsman) = (r.members(mine)[0], r.members(near)[0]);
    r.command(ME, &men(&r, &[mine]), Verb::AttackMove, (60, 40), Some(pick), false).expect("the order is taken");
    let mut shots = 0;
    for _ in 0..600 {
        let was = r.sim.figures[r.fighters[man].sim].firing;
        run_unhurt(&mut r, swordsman, 1);
        let f = &r.sim.figures[r.fighters[man].sim];
        shots += usize::from(f.firing > was && f.target == Some(other));
    }
    assert!(shots > 8, "{shots} shots at the man across the line");
    for (k, engine) in r.members(ram).into_iter().enumerate() {
        let at = (5, 5 + 4 * k as u8);
        movement::place(&mut r, engine, at.0, at.1);
        r.fighters[engine].target = at;
    }
    r.settle();
    r.run(600);
    assert!(r.fighters[man].x > 40, "the way is open");
}

/// Ablation: `reform_gate |= stopped` in `engage`.
#[test]
fn archers_stopped_on_their_way_into_line_form_up_when_the_enemy_is_gone() {
    let (mut r, mine, pick) = ranks();
    spread(&mut r, &mine);
    movement::place(&mut r, pick, 30, 40);
    r.fighters[pick].target = (30, 40);
    r.settle();
    r.command(ME, &mine, Verb::Line, PICK, None, false).expect("the order is taken");
    run_unhurt(&mut r, pick, 100);
    movement::place(&mut r, pick, 75, 75);
    r.fighters[pick].target = (75, 75);
    r.settle();
    r.run(400);
    let now = cells(&r, &mine);
    let alone = now.iter().filter(|a| now.iter().filter(|b| chebyshev(a.0 as i16, a.1 as i16, b.0 as i16, b.1 as i16) <= 1).count() < 2).count();
    assert_eq!(alone, 0, "{now:?}");
}

/// Ablation: `is_modern` for `engages` in `keeps_its_places`.
#[test]
fn an_archer_left_behind_on_a_move_is_called_back_at_the_reform() {
    let (mut r, mine, pick) = ranks();
    movement::place(&mut r, pick, 75, 75);
    r.fighters[pick].target = (75, 75);
    r.settle();
    r.command(ME, &mine, Verb::Move, (22, 45), None, false).expect("the order is taken");
    r.run(400);
    let man = mine[0] as usize;
    movement::place(&mut r, man, 40, 45);
    r.fighters[man].target = (40, 45);
    r.settle();
    r.run(900);
    assert!(r.fighters[man].x < 30);
}

/// Ablation: `barred = 4` at the give-up in `request_path_with`.
#[test]
fn an_archer_who_gave_up_his_way_into_line_is_called_again() {
    let (mut r, mine, pick) = ranks();
    movement::place(&mut r, pick, 75, 75);
    r.fighters[pick].target = (75, 75);
    let man = mine[0] as usize;
    movement::place(&mut r, man, 28, 39);
    r.fighters[man].target = (28, 39);
    let wall = |r: &mut BattleRunner, shut: bool| {
        for y in 0..DIM - 2 {
            let flags = &mut r.field.cells[y * DIM + 26].flags;
            *flags = if shut { *flags | crate::terrain::flag::IMPASSABLE } else { *flags & !crate::terrain::flag::IMPASSABLE };
        }
        r.rebuild_blocked();
    };
    wall(&mut r, true);
    r.settle();
    r.command(ME, &mine, Verb::Line, PICK, None, false).expect("the order is taken");
    r.run(700);
    assert_eq!((r.fighters[man].x, r.fighters[man].barred), (27, 4));
    wall(&mut r, false);
    r.run(1100);
    assert!(r.fighters[man].x < 26);
}

/// Ablation: `State::Chasing` in `nobody_walks`.
#[test]
fn a_man_out_of_a_fight_does_not_make_the_others_form_up() {
    let (mut r, mine, pick) = ranks();
    r.command(ME, &mine, Verb::Stop, PICK, None, false).expect("the order is taken");
    r.run(100);
    spread(&mut r, &mine);
    for &m in &mine {
        let sim = r.fighters[m as usize].sim;
        r.sim.figures[sim].state = State::Idle;
    }
    r.sim.figures[r.fighters[mine[0] as usize].sim].state = State::Chasing;
    movement::place(&mut r, pick, 30, 40);
    r.fighters[pick].target = (30, 40);
    r.settle();
    run_unhurt(&mut r, pick, 100);
    let now = cells(&r, &mine[1..]);
    kill(&mut r, pick);
    r.run(300);
    assert_eq!(cells(&r, &mine[1..]), now);
}

/// Ablation: `barred < 4` in `press_attack`.
#[test]
fn an_archer_who_found_no_route_looks_again() {
    let mut r = duel(&[(Troop::Archers, 1)], &[(Troop::Peasants, 1)]);
    let [mine, foe] = [Troop::Archers, Troop::Peasants].map(|t| unit_of_troop(&r, t));
    for y in 30..50 {
        r.field.cells[y * DIM + 30].flags |= crate::terrain::flag::IMPASSABLE;
    }
    r.rebuild_blocked();
    put(&mut r, mine, 29, 40);
    put(&mut r, foe, 60, 40);
    r.units.get_mut(foe).halted = true;
    let (man, pick) = (r.members(mine)[0], r.members(foe)[0]);
    r.command(ME, &men(&r, &[mine]), Verb::Move, (60, 40), Some(pick), false).expect("the order is taken");
    while r.fighters[man].at_target() {
        r.step();
    }
    while !r.fighters[man].progress.free {
        r.step();
    }
    r.fighters[man].barred = 4;
    r.fighters[man].drop_route();
    run_unhurt(&mut r, pick, 900);
    assert!(r.fighters[man].x >= 45, "{}", r.fighters[man].x);
}

/// Ablation: `shoots_on` before `engine_to_meet` in `orders/movement.rs`.
#[test]
fn an_archer_shooting_his_pick_leaves_an_engine_beside_him() {
    let mut r = duel(&[(Troop::Archers, 1)], &[(Troop::Peasants, 1), (Troop::BatteringRams, 1)]);
    r.ai.quirks.set_reproduced(Quirk::EnginesCannotBeReached, false);
    let [mine, foe, ram] = [Troop::Archers, Troop::Peasants, Troop::BatteringRams].map(|t| unit_of_troop(&r, t));
    for (unit, x, y) in [(mine, 20, 40), (foe, 30, 40), (ram, 21, 41)] {
        put(&mut r, unit, x, y);
        r.units.get_mut(unit).halted = unit != mine;
    }
    let (man, pick) = (r.members(mine)[0], r.members(foe)[0]);
    r.command(ME, &men(&r, &[mine]), Verb::Move, (30, 40), Some(pick), false).expect("the order is taken");
    run_unhurt(&mut r, pick, 200);
    let f = &r.sim.figures[r.fighters[man].sim];
    assert_eq!((f.state, f.target), (State::Idle, Some(r.fighters[pick].sim)));
}

/// Ablation: `State::Melee` in `stands`.
#[test]
fn a_man_in_a_fight_does_not_make_the_others_form_up() {
    let mut r = duel(&[(Troop::Archers, 8)], &[(Troop::Peasants, 1)]);
    let [mine, foe] = [Troop::Archers, Troop::Peasants].map(|t| unit_of_troop(&r, t));
    let (all, pick) = (men(&r, &[mine]), r.members(foe)[0]);
    r.units.get_mut(foe).halted = true;
    put(&mut r, foe, 75, 75);
    r.command(ME, &all, Verb::Stop, PICK, None, false).expect("the order is taken");
    r.run(100);
    spread(&mut r, &all);
    movement::place(&mut r, pick, 16, 33);
    r.fighters[pick].target = (16, 33);
    r.settle();
    r.meet(pick, all[0] as usize);
    let was = cells(&r, &all);
    let mut fought = 0;
    for _ in 0..900 {
        for &m in all.iter().chain(&[pick as u8]) {
            let sim = r.fighters[m as usize].sim;
            (r.sim.figures[sim].hits, r.sim.figures[sim].men) = (0, 9);
        }
        r.step();
        fought += usize::from(r.sim.figures[r.fighters[all[0] as usize].sim].state == State::Melee);
    }
    assert!(fought > 400, "{fought}");
    kill(&mut r, pick);
    r.run(700);
    assert_eq!(cells(&r, &all), was);
}
