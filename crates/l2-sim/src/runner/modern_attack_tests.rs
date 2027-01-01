//! C459: Modern archers pointed at one enemy. Each test names the line whose removal turns it red.

use super::modern_tests::*;
use super::*;

pub(super) const PICK: (u8, u8) = (36, 40);

/// Sixteen archers in four ranks from (20, 38), the front one 13 cells from the enemy they will be pointed at, the last 16.
pub(super) fn ranks() -> (BattleRunner, Vec<u8>, usize) {
    let mut r = duel(&[(Troop::Archers, 16)], &[(Troop::Peasants, 1)]);
    let units: Vec<usize> = (1..=MAX_UNITS).filter(|&u| r.units.get(u).is_live() && r.units.get(u).owner == ME).collect();
    let mine = men(&r, &units);
    for &u in &units {
        put(&mut r, u, 70, 70);
    }
    for (k, &m) in mine.iter().enumerate() {
        let at = (20 + (k % 4) as u8, 38 + (k / 4) as u8);
        movement::place(&mut r, m as usize, at.0, at.1);
        r.fighters[m as usize].target = at;
    }
    let foe = unit_of_troop(&r, Troop::Peasants);
    put(&mut r, foe, PICK.0, PICK.1);
    r.units.get_mut(foe).halted = true;
    let pick = r.members(foe)[0];
    r.settle();
    announce(&mut r);
    (r, mine, pick)
}

/// The men three cells apart from (16, 34).
pub(super) fn spread(r: &mut BattleRunner, mine: &[u8]) {
    for (k, &m) in mine.iter().enumerate() {
        let at = (16 + 3 * (k % 4) as u8, 34 + 3 * (k / 4) as u8);
        movement::place(r, m as usize, at.0, at.1);
        r.fighters[m as usize].target = at;
    }
}

pub(super) fn cells(r: &BattleRunner, mine: &[u8]) -> Vec<(u8, u8)> {
    mine.iter().map(|&m| (r.fighters[m as usize].x, r.fighters[m as usize].y)).collect()
}

pub(super) fn run_unhurt(r: &mut BattleRunner, pick: usize, ticks: u32) {
    for _ in 0..ticks {
        r.step();
        r.sim.figures[r.fighters[pick].sim].hits = 0;
        r.sim.figures[r.fighters[pick].sim].men = 9;
    }
}

/// Ablations: the `stand_down` call in `run_verb` (the unit forms up at `reTarg`); `keeps_its_places` in `step` (at 500 frames);
/// `shoots_his_pick` in `friendly_step` and in `can_trade`.
#[test]
fn archers_in_range_stand_and_the_others_walk_just_far_enough() {
    for verb in [Verb::Move, Verb::AttackMove] {
        let (mut r, mine, pick) = ranks();
        let gap = |c: &(u8, u8)| chebyshev(c.0 as i16, c.1 as i16, PICK.0 as i16, PICK.1 as i16);
        let start = cells(&r, &mine);
        assert_eq!(start.iter().filter(|c| gap(c) > 15).count(), 4);
        r.command(ME, &mine, verb, PICK, Some(pick), false).expect("the order is taken");
        run_unhurt(&mut r, pick, 700);
        let now = cells(&r, &mine);
        for (was, is) in start.iter().zip(&now) {
            assert!(gap(is) <= 15 && (gap(was) > 15 || was == is), "{verb:?}: {was:?} went to {is:?}");
        }
        assert!(mine.iter().all(|&m| r.sim.figures[r.fighters[m as usize].sim].target == Some(r.fighters[pick].sim)));
        kill(&mut r, pick);
        r.run(700);
        assert_eq!(cells(&r, &mine), now, "{verb:?}: nobody forms up when he is dead");
        assert_eq!(r.units.get(r.unit_of(mine[0] as usize)).ordered_target, None);
    }
}

/// Ablation: the `stand_down` arm of the release in `engage`.
#[test]
fn archers_who_shot_an_enemy_unasked_keep_their_places_when_he_is_dead() {
    let (mut r, mine, pick) = ranks();
    r.command(ME, &mine, Verb::Stop, PICK, None, false).expect("the order is taken");
    r.run(100);
    spread(&mut r, &mine);
    movement::place(&mut r, pick, 30, 40);
    r.fighters[pick].target = (30, 40);
    r.settle();
    run_unhurt(&mut r, pick, 100);
    let now = cells(&r, &mine);
    kill(&mut r, pick);
    r.run(300);
    assert_eq!(cells(&r, &mine), now);
}

/// Kills the man in slot `i`.
pub(super) fn kill(r: &mut BattleRunner, i: usize) {
    let sim = r.fighters[i].sim;
    (r.sim.figures[sim].state, r.sim.figures[sim].men) = (State::Dead, 0);
}

/// Ablation: `drop_dead_pick` in `engage`.
#[test]
fn nobody_walks_on_to_a_dead_man() {
    let (mut r, mine, pick) = ranks();
    movement::place(&mut r, pick, 70, 40);
    r.fighters[pick].target = (70, 40);
    r.settle();
    r.command(ME, &mine, Verb::Move, (70, 40), Some(pick), false).expect("the order is taken");
    run_unhurt(&mut r, pick, 60);
    let was = cells(&r, &mine);
    kill(&mut r, pick);
    r.run(200);
    assert!(was.iter().zip(cells(&r, &mine)).all(|(was, is)| is.0 <= was.0 + 1));
}

/// Ablations: the `is_in_range` return in `aim_at_ordered`, and its `filter`; `picked_enemy` beside `NO_TARGET_RESET`.
#[test]
fn an_archer_with_no_way_to_his_pick_shoots_who_is_in_reach() {
    let mut r = duel(&[(Troop::Archers, 1)], &[(Troop::Peasants, 1), (Troop::Swordsmen, 1)]);
    let [mine, far, near] = [Troop::Archers, Troop::Peasants, Troop::Swordsmen].map(|t| unit_of_troop(&r, t));
    for (unit, x) in [(mine, 20), (far, 60), (near, 28)] {
        put(&mut r, unit, x, 40);
        r.units.get_mut(unit).halted = unit != mine;
    }
    for y in 0..DIM {
        r.field.cells[y * DIM + 24].surface = crate::siege::SURFACE_WATER;
        r.field.cells[y * DIM + 24].flags |= crate::terrain::flag::IMPASSABLE;
    }
    r.rebuild_blocked();
    let (pick, other) = (r.members(far)[0], r.fighters[r.members(near)[0]].sim);
    let bow = r.fighters[r.members(mine)[0]].sim;
    r.sim.figures[bow].reload_counter = 45;
    r.command(ME, &men(&r, &[mine]), Verb::Move, (60, 40), Some(pick), false).expect("the order is taken");
    r.run(20);
    assert_eq!((r.sim.figures[bow].firing, r.sim.figures[bow].target), (0, None), "out of reach");
    r.run(40);
    let man = &r.fighters[r.members(mine)[0]];
    assert_eq!((man.x, r.sim.figures[man.sim].state, r.sim.figures[man.sim].target), (20, State::Idle, Some(other)));
    let (near, unit) = (r.members(near)[0], r.unit_of(r.members(mine)[0]));
    movement::place(&mut r, near, 70, 70);
    r.fighters[near].target = (70, 70);
    r.settle();
    r.run(200);
    assert_eq!(r.units.get(unit).ordered_target, Some(r.fighters[pick].sim as u16), "he may yet come in reach");
}

/// Ablation: `picked_enemy` in `arrived`.
#[test]
fn a_queued_order_waits_until_the_picked_enemy_is_dead() {
    let (mut r, mine, pick) = ranks();
    r.command(ME, &mine, Verb::AttackMove, PICK, Some(pick), false).expect("the order is taken");
    r.command(ME, &mine, Verb::Move, (20, 65), None, true).expect("the order is taken");
    run_unhurt(&mut r, pick, 300);
    assert!(cells(&r, &mine).iter().all(|c| c.1 < 50), "he is alive");
    kill(&mut r, pick);
    r.run(700);
    assert!(cells(&r, &mine).iter().all(|c| c.1 > 58), "then they go on");
}

/// Ablation: the `None` for `bows` after `order_with` in `run_verb`.
#[test]
fn an_attack_move_at_a_man_just_dead_still_goes() {
    let (mut r, mine, pick) = ranks();
    movement::place(&mut r, pick, 60, 40);
    r.fighters[pick].target = (60, 40);
    r.settle();
    kill(&mut r, pick);
    r.command(ME, &mine, Verb::AttackMove, (60, 40), Some(pick), false).expect("the order is taken");
    r.run(700);
    let now = cells(&r, &mine);
    assert!(now.iter().all(|c| c.0 > 40), "{now:?}");
}
