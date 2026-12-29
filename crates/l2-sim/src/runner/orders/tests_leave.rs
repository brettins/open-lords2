//! A man ordered out of a fight: one step before anyone can meet him. #492

use crate::figure::State;
use crate::runner::movement::place;
use crate::runner::*;
use crate::Troop;

/// A swordsman at (20, 20) in melee with a pikeman beside him at `foe`; `first` deploys the swordsman ahead of the pikeman.
fn fighting(foe: (u8, u8), first: bool) -> (BattleRunner, usize, usize) {
    let (s, p) = ([(Troop::Swordsmen, 1)], [(Troop::Pikemen, 1)]);
    let mut r = if first { BattleRunner::deploy(blank_field(), &s, &p) } else { BattleRunner::deploy(blank_field(), &p, &s) };
    let find = |r: &BattleRunner, t| r.fighters.iter().position(|f| f.troop == t).unwrap();
    let (man, pike) = (find(&r, Troop::Swordsmen), find(&r, Troop::Pikemen));
    assert_eq!(man < pike, first);
    place(&mut r, man, 20, 20);
    place(&mut r, pike, foe.0, foe.1);
    for i in [man, pike] {
        r.fighters[i].target = (r.fighters[i].x, r.fighters[i].y);
    }
    let (a, b) = (r.fighters[man].sim, r.fighters[pike].sim);
    r.sim.engage(a, b);
    (r, man, pike)
}

fn step_both(r: &mut BattleRunner) {
    r.step_one(0);
    r.step_one(1);
}

/// `Melee_AdjacentEnemyDir` (`0x004972F9`, `00490000.c:2959`) answers 8 while `+0x18D` is set, and `BattleMan_StateMelee`
/// (`0x004831D8`, `00480000.c:1399-1401`) spends the other man's frame on state 8 `[V]`. Ablations: `sees_neighbours` in
/// `enemy_to_meet`; the `return` of the `!mutual` arm in `step_one`, which fails `first == false`, the pikeman stepping first.
#[test]
fn a_man_ordered_out_of_a_fight_steps_away_before_he_is_met() {
    for first in [true, false] {
        let (mut r, man, pike) = fighting((20, 21), first);
        let unit = r.unit_of(man);
        r.send_figure(unit, man, 20, 10, false);
        step_both(&mut r);
        assert_eq!((r.fighters[man].x, r.fighters[man].y), (20, 19), "swordsman first: {first}");
        assert_eq!(r.sim.figures[r.fighters[man].sim].state, State::Idle);
        assert_eq!(r.sim.figures[r.fighters[pike].sim].state, State::Chasing);
    }
}

/// `BattleMan_Step` clears `+0x18D` after the one look (`00480000.c:6420`) `[V]`. Ablation: `just_ordered = false` in `step_one`.
#[test]
fn he_is_met_when_an_enemy_is_beside_him_after_that_step() {
    let (mut r, man, pike) = fighting((20, 21), true);
    let unit = r.unit_of(man);
    r.send_figure(unit, man, 20, 10, false);
    r.step_one(man);
    place(&mut r, pike, 21, 18);
    for _ in 0..200 {
        r.step_one(man);
    }
    assert_eq!((r.fighters[man].x, r.fighters[man].y), (20, 19));
    assert_eq!(r.sim.figures[r.fighters[man].sim].state, State::Melee);
}

/// An enemy on the cell he steps to is struck: `Cell_TryEnter` answers 999 (`00480000.c:6476-6498`) `[V]`.
/// Ablation: `step_at_enemy` in `enter_cell`.
#[test]
fn a_man_ordered_through_the_enemy_beside_him_strikes_him() {
    let (mut r, man, pike) = fighting((20, 19), true);
    let unit = r.unit_of(man);
    r.send_figure(unit, man, 20, 10, false);
    r.step_one(man);
    let sim = r.fighters[man].sim;
    assert_eq!((r.sim.figures[sim].state, r.sim.figures[sim].opponent), (State::Melee, Some(r.fighters[pike].sim)));
}
