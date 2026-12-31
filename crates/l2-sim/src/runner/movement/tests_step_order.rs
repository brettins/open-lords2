//! What `BattleMan_Step` (`0x0048F1DD`) asks first: the pot beside a man, his route, then his target. #438

use crate::figure::State;
use crate::pathfind::Pos;
use crate::runner::movement::place;
use crate::runner::*;
use crate::Troop;

fn man_and_pot(troop: Troop) -> (BattleRunner, usize, usize) {
    let mut r = BattleRunner::deploy(blank_field(), &[(troop, 1)], &[(Troop::Oil, 1)]);
    let man = r.fighters.iter().position(|f| f.troop == troop).unwrap();
    let pot = r.fighters.iter().position(|f| f.troop == Troop::Oil).unwrap();
    place(&mut r, man, 10, 10);
    place(&mut r, pot, 40, 40);
    (r, man, pot)
}

/// `Melee_AdjacentEnemyDir` is asked before arrival (`00480000.c:6416-6430`, `:6601`) `[V]`. Ablation: `!landed` in `step_one`.
#[test]
fn a_man_arriving_beside_a_pot_strikes_it() {
    for route in [vec![], vec![Pos::new(12, 10), Pos::new(11, 10)]] {
        let (mut r, man, pot) = man_and_pot(Troop::Swordsmen);
        place(&mut r, pot, 13, 10);
        r.fighters[man].target = (12, 10);
        r.fighters[man].path = route;
        let sim = r.fighters[man].sim;
        for _ in 0..200 {
            r.step_one(man);
            if r.sim.figures[sim].opponent.is_some() {
                break;
            }
        }
        assert_eq!((r.fighters[man].x, r.fighters[man].y), (12, 10));
        assert_eq!(r.sim.figures[sim].opponent, Some(r.fighters[pot].sim));
    }
}

/// `BattleMan_StateIdle` (`0x004832EA`) never calls `BattleMan_Step` `[V]`. Ablation: `!idle` before `adjacent_oil` in `step_one`.
#[test]
fn a_man_already_standing_on_his_target_leaves_a_pot_alone() {
    let (mut r, man, pot) = man_and_pot(Troop::Swordsmen);
    r.fighters[man].target = (10, 10);
    place(&mut r, pot, 11, 10);
    r.step_one(man);
    assert_eq!(r.sim.figures[r.fighters[man].sim].opponent, None);
}

fn archer_with_nothing_to_shoot() -> (BattleRunner, usize, usize) {
    let (mut r, man, pot) = man_and_pot(Troop::Archers);
    let sim = r.fighters[man].sim;
    r.sim.figures[sim].state = State::Shooting;
    r.sim.figures[sim].target = None;
    r.fighters[man].target = (20, 10);
    (r, man, pot)
}

/// `BattleMan_StateCloseToAttack` (`0x00484BF9`, `00480000.c:1999-2010`): the spent route takes one `BattleMan_Step`, state 5 the next `[V]`.
/// Ablation: `f.route_spent ||` in `close_to_attack_tick`.
#[test]
fn an_archer_whose_target_is_gone_spends_his_route_before_he_idles() {
    let (mut r, man, _) = archer_with_nothing_to_shoot();
    let sim = r.fighters[man].sim;
    r.fighters[man].route_spent = true;
    r.step_one(man);
    assert_eq!((r.sim.figures[sim].state, r.fighters[man].route_spent), (State::Shooting, false));
    r.step_one(man);
    assert_eq!(r.sim.figures[sim].state, State::Idle);
}

/// `onRoute` gives the direction before the target does (`00480000.c:6422-6430`) `[V]`. Ablations: `!f.path.is_empty()` in
/// `close_to_attack_tick`; `path.is_empty()` beside `at_target` in `step_one`.
#[test]
fn an_archer_whose_target_is_gone_walks_his_route_to_its_end() {
    let (mut r, man, _) = archer_with_nothing_to_shoot();
    let sim = r.fighters[man].sim;
    r.fighters[man].path = vec![Pos::new(12, 10), Pos::new(11, 10)];
    for _ in 0..200 {
        r.step_one(man);
        if r.sim.figures[sim].state == State::Idle {
            break;
        }
    }
    assert_eq!(r.sim.figures[sim].state, State::Idle);
    let f = &r.fighters[man];
    assert_eq!(((f.x, f.y), f.target, f.route_spent), ((12, 10), (12, 10), false));
}

/// `00480000.c:2003`, `:6416`: the step that would stand him asks for a pot first `[V]`. Ablation: `pot ||` in `close_to_attack_tick`.
#[test]
fn an_archer_whose_target_is_gone_strikes_a_pot_beside_him() {
    let (mut r, man, pot) = archer_with_nothing_to_shoot();
    place(&mut r, pot, 11, 10);
    r.step_one(man);
    assert_eq!(r.sim.figures[r.fighters[man].sim].opponent, Some(r.fighters[pot].sim));
}

/// `Path_Extract` (`0x00472392`, `00470000.c:1052-1054`) answers 150 for the next cell: no route, `barred` stays, state 1 for
/// 100 frames (`00480000.c:6592-6594`) `[V]`. Ablation: the `chebyshev(start, dest) < 2` arm in `request_path_with`.
#[test]
fn a_man_beside_a_taken_target_is_given_no_route() {
    let (mut r, man, pot) = man_and_pot(Troop::Swordsmen);
    place(&mut r, pot, 11, 10);
    r.fighters[man].target = (11, 10);
    r.fighters[man].barred = 2;
    r.request_path_with(man, false);
    let f = &r.fighters[man];
    assert_eq!((f.path.is_empty(), f.barred, f.delay), (true, 2, 100));
}

/// `Melee_AdjacentEnemyDir` answers 8 while `+0x18D` is set (`00490000.c:2959`), one step after an order `[V]`. Ablations: `sees_neighbours`
/// in `pot_to_strike`; `f.just_ordered = true` in `send_figure`; `just_ordered = false` before the `pot` arm of `step_one`.
#[test]
fn the_first_step_after_an_order_leaves_a_pot_alone() {
    let (mut r, man, pot) = man_and_pot(Troop::Swordsmen);
    place(&mut r, pot, 10, 11);
    let unit = r.unit_of(man);
    r.send_figure(unit, man, 10, 5, false);
    r.step_one(man);
    let sim = r.fighters[man].sim;
    assert_eq!((r.sim.figures[sim].opponent, r.fighters[man].y), (None, 9));
    place(&mut r, pot, 11, 7);
    for _ in 0..100 {
        r.step_one(man);
    }
    assert_eq!(r.sim.figures[sim].opponent, Some(r.fighters[pot].sim), "the step after sees one");

    let (mut r, man, pot) = man_and_pot(Troop::Swordsmen);
    place(&mut r, pot, 10, 11);
    r.fighters[man].target = (10, 5);
    r.step_one(man);
    assert_eq!(r.sim.figures[r.fighters[man].sim].opponent, Some(r.fighters[pot].sim));
}

/// `BattleMan_Step(1)` returns on the landing frame (`00480000.c:6404`) `[V]`. Ablation: `|| (landed && shooting)` in `step_one`.
#[test]
fn an_archer_closing_to_attack_decides_the_frame_after_he_lands() {
    let (mut r, man, _) = archer_with_nothing_to_shoot();
    let sim = r.fighters[man].sim;
    r.fighters[man].progress.begin_crossing();
    while !r.fighters[man].progress.free {
        r.step_one(man);
    }
    assert_eq!(r.sim.figures[sim].state, State::Shooting);
    r.step_one(man);
    assert_eq!(r.sim.figures[sim].state, State::Idle);
}

/// `[D]` `just_ordered` rides bit 7 of the `polar` byte. Ablation: `| (self.just_ordered as u8) << 7` in `encode`.
#[test]
fn a_saved_game_keeps_the_order_not_yet_stepped() {
    use l2_net::{Canonical, Decode, Encode, Reader};
    let (mut r, man, _) = man_and_pot(Troop::Swordsmen);
    r.fighters[man].just_ordered = true;
    let mut out = Canonical::recording();
    r.encode(&mut out);
    let bytes = out.finish().bytes.unwrap();
    assert!(BattleRunner::decode(&mut Reader::new(&bytes)).unwrap().fighters[man].just_ordered);
}

/// `BattleMan_SetPath` (`00480000.c:6559`) leaves `barred`; the step that follows clears it (`:6582`) `[V]`.
/// Ablations: `f.barred = 0` beside `f.path = path` in `request_path_with`; the one in `move_into`.
#[test]
fn a_route_leaves_barred_and_the_step_after_it_clears_it() {
    let (mut r, man, _) = man_and_pot(Troop::Swordsmen);
    r.fighters[man].target = (30, 10);
    r.fighters[man].barred = 2;
    r.request_path_with(man, false);
    assert_eq!((r.fighters[man].path.is_empty(), r.fighters[man].barred), (false, 2));
    r.step_one(man);
    assert_eq!((r.fighters[man].x == 10, r.fighters[man].barred), (false, 0));
}
