//! Issue 201: a Modern order to part of a unit. `BattleUnits_RegroupSelection` (0x00478987) does the
//! split, on the order where the original does it on the selection's release. Each test names the
//! line whose removal turns it red.

use super::modern_tests::*;
use super::*;

const FIGURES: usize = 8;

fn one_unit() -> (BattleRunner, usize) {
    let r = duel(&[(Troop::Swordsmen, 16)], &[(Troop::Peasants, 1)]);
    let unit = unit_of_troop(&r, Troop::Swordsmen);
    assert_eq!(r.members(unit).len(), FIGURES);
    (r, unit)
}

/// Ablate the `regroup_men` arm of `units_of_men` (answer `unit`): the whole unit walks.
#[test]
fn an_order_to_one_man_of_a_unit_takes_him_out_of_it_and_orders_only_him() {
    let (mut r, unit) = one_unit();
    put(&mut r, unit, 20, 40);
    let man = r.members(unit)[1];
    let stay = (r.units.get(unit).target_x, r.units.get(unit).target_y);
    assert_eq!(r.command(ME, &[man as u8], Verb::Move, (40, 40), None, false), Some(0));
    let made = r.unit_of(man);
    assert_ne!(made, unit);
    assert_eq!((r.members(made), r.members(unit).len()), (vec![man], FIGURES - 1));
    assert_eq!((r.units.get(made).target_x, r.units.get(made).target_y), (40, 40));
    assert_eq!((r.units.get(unit).target_x, r.units.get(unit).target_y), stay, "the rest were not ordered");
    assert!(r.sim.figures.iter().all(|f| f.selected == 0));
}

fn my_units(r: &BattleRunner) -> usize {
    (1..=MAX_UNITS).filter(|&u| r.units.get(u).owner == ME).count()
}

/// Ablate the `part.len() == self.members(unit).len()` test: a whole unit is remade on every order.
#[test]
fn an_order_to_every_man_of_a_unit_makes_no_unit() {
    let (mut r, unit) = one_unit();
    let (all, before) = (men(&r, &[unit]), my_units(&r));
    r.command(ME, &all, Verb::Move, (40, 40), None, false);
    assert_eq!((r.members(unit).len(), my_units(&r)), (FIGURES, before));
}

/// Ablate the `modes[made]` copy: the men who leave a holding unit engage as if never ordered.
#[test]
fn the_men_who_leave_keep_the_stance_of_the_unit_they_left() {
    let (mut r, unit) = one_unit();
    r.command(ME, &men(&r, &[unit]), Verb::Hold, (0, 0), None, false);
    let man = r.members(unit)[0];
    r.command(ME, &[man as u8], Verb::Line, (0, 0), None, false);
    assert!(r.modern.mode(r.unit_of(man)).passive);
}

/// Ablate the `retain` of the living in `command`: a dead man named by a late order refuses it, or
/// is given a unit. Ablate `o == 0` in the owner test: the order for the others is refused.
#[test]
fn a_dead_man_in_the_list_is_dropped_and_the_others_are_ordered() {
    let (mut r, unit) = one_unit();
    let m = r.members(unit);
    let dead = r.fighters[m[0]].sim;
    r.sim.figures[dead].men = 0;
    r.sim.figures[dead].owner = 0;
    assert_eq!(r.command(ME, &[m[0] as u8, m[1] as u8], Verb::Move, (40, 40), None, false), Some(0));
    assert_eq!(r.members(r.unit_of(m[1])), vec![m[1]]);
}

/// Ablate the `regroup_men` arm of `units_of_men`: the men stay one unit. The last man is the whole
/// of what is left, so he keeps the unit.
#[test]
fn every_man_of_a_unit_can_be_sent_off_alone() {
    let (mut r, unit) = one_unit();
    let (was, before) = (r.members(unit), my_units(&r));
    for (k, &m) in was.iter().enumerate() {
        r.command(ME, &[m as u8], Verb::Move, (30 + k as u8 * 3, 50), None, false);
    }
    assert_eq!(my_units(&r), before + FIGURES - 1, "the last man keeps the unit, the rest have one each");
    assert!(was.iter().all(|&m| r.members(r.unit_of(m)) == vec![m]));
}

/// Ablate the `recentre` in `units_of_men`: the new unit stands at (0, 0), and `V` sends its man to the corner.
#[test]
fn a_man_who_leaves_his_unit_turns_where_he_stands() {
    let (mut r, unit) = one_unit();
    put(&mut r, unit, 20, 40);
    let man = r.members(unit)[1];
    r.command(ME, &[man as u8], Verb::Column, (0, 0), None, false);
    let made = r.unit_of(man);
    assert_ne!(made, unit);
    assert_eq!((r.units.get(made).target_x, r.units.get(made).target_y), (21, 40));
}

/// Two units of eight whose charges are over, `foe` at `(20, 42)`.
fn stood_down() -> (BattleRunner, usize, usize) {
    let mut r = duel(&[(Troop::Swordsmen, 16)], &[(Troop::Pikemen, 16)]);
    let (mine, foe) = (unit_of_troop(&r, Troop::Swordsmen), unit_of_troop(&r, Troop::Pikemen));
    put(&mut r, mine, 20, 40);
    put(&mut r, foe, 20, 42);
    r.command(ME, &men(&r, &[mine]), Verb::Stop, (0, 0), None, false);
    r.command(FOE, &men(&r, &[foe]), Verb::Stop, (0, 0), None, false);
    for unit in [mine, foe] {
        r.modern.modes[unit].engaged = true;
        r.units.get_mut(unit).halted = true;
        for m in r.members(unit) {
            let sim = r.fighters[m].sim;
            r.sim.figures[sim].state = State::Standing;
        }
    }
    (r, mine, foe)
}

/// `[I]` ours, #497. Ablations: `|| stood` out of `engage`; `contains` to "every man" in `chase_is_over` (a man a
/// friend swapped with is `Idle`); `at_rest` to `state == State::Standing` in it (#534).
#[test]
fn two_units_left_standing_side_by_side_fight_on() {
    for idle in ["none", "one", "all"] {
        let (mut r, mine, foe) = stood_down();
        for unit in [mine, foe] {
            let far = *r.members(unit).iter().max_by_key(|&&m| r.fighters[m].y.abs_diff(if unit == mine { 42 } else { 41 })).unwrap();
            let men = if idle == "all" { r.members(unit) } else { vec![far; usize::from(idle == "one")] };
            for m in men {
                let sim = r.fighters[m].sim;
                r.sim.figures[sim].state = State::Idle;
                if idle == "all" {
                    r.fighters[m].target = (r.fighters[m].x, r.fighters[m].y);
                }
            }
        }
        let fought = (0..1000).any(|_| {
            r.step();
            r.sim.figures.iter().any(|f| f.state == State::Melee)
        });
        assert!(fought, "idle: {idle}");
    }
}

/// `Order_ChargeNearest` (`0x0048C8AF`, `00480000.c:5111-5112`). Ablations: `drop_route()`, then `barred = 0`, out of `drop_charged_routes`.
#[test]
fn a_charge_forgets_each_mans_old_route() {
    let (mut r, mine, _) = stood_down();
    let m = r.members(mine)[0];
    r.fighters[m].path = vec![Pos::new(10, 10)];
    r.fighters[m].barred = 4;
    r.engage(mine);
    assert!(r.fighters[m].path.is_empty());
    assert_eq!(r.fighters[m].barred, 0);
}

/// `[I]` ours, #497: bodies and engines near are no enemy man. Ablation: `is_siege` out of `living_foes`.
#[test]
fn a_unit_standing_among_bodies_does_not_cross_the_map() {
    let (mut r, mine, foe) = stood_down();
    let men = r.members(foe);
    let ram = r.fighters[men[0]].sim;
    r.fighters[men[0]].troop = Troop::BatteringRams;
    r.sim.figures[ram].troop = Troop::BatteringRams;
    for &m in &men[1..men.len() - 1] {
        let sim = r.fighters[m].sim;
        r.sim.figures[sim].state = State::Dead;
        r.sim.figures[sim].men = 0;
    }
    crate::runner::movement::place(&mut r, men[men.len() - 1], 70, 5);
    r.units.get_mut(mine).in_melee = true;
    r.engage(mine);
    assert!(r.members(mine).iter().all(|&m| r.sim.figures[r.fighters[m].sim].state == State::Standing));
}

/// C441: struck, a bowman fights hand to hand though no man of his unit is shooting; a comrade free of the fight shoots.
/// Ablation: `men_at_engines` for `men_fighting` in `engage`.
#[test]
fn a_struck_archer_stays_in_the_fight() {
    for archers in [1, 4] {
        let mut r = duel(&[(Troop::Archers, archers)], &[(Troop::Swordsmen, archers)]);
        let (mine, foe) = (unit_of_troop(&r, Troop::Archers), unit_of_troop(&r, Troop::Swordsmen));
        put(&mut r, mine, 20, 40);
        put(&mut r, foe, 20, 41);
        r.units.get_mut(foe).halted = true;
        announce(&mut r);
        let free = (archers > 1).then(|| r.members(mine)[3]);
        for (a, b) in r.members(mine).into_iter().zip(r.members(foe)).filter(|&(a, _)| Some(a) != free) {
            let (a, b) = (r.fighters[a].sim, r.fighters[b].sim);
            r.sim.figures[a].men = 99;
            r.sim.figures[b].men = 99;
            r.sim.engage(b, a);
        }
        for tick in 0..100 {
            r.step();
            for m in r.members(mine).into_iter().filter(|&m| Some(m) != free) {
                assert_eq!(r.sim.figures[r.fighters[m].sim].state, State::Melee, "{archers} archers, tick {tick}");
            }
            if let (0, Some(m)) = (tick, free) {
                assert_eq!(r.sim.figures[r.fighters[m].sim].state, State::Shooting);
            }
        }
    }
}

/// C441: each archer whose fight is over shoots again from where he stands, though a comrade is already shooting.
/// Ablation: `back ||` out of `aim_within`.
#[test]
fn archers_who_win_their_fights_all_shoot_again() {
    let mut r = duel(&[(Troop::Archers, 4)], &[(Troop::Swordsmen, 4), (Troop::Pikemen, 4)]);
    let (mine, foe) = (unit_of_troop(&r, Troop::Archers), unit_of_troop(&r, Troop::Swordsmen));
    let far = unit_of_troop(&r, Troop::Pikemen);
    put(&mut r, mine, 20, 40);
    put(&mut r, foe, 20, 41);
    put(&mut r, far, 20, 50);
    r.command(FOE, &men(&r, &[far]), Verb::Hold, (0, 0), None, false);
    announce(&mut r);
    let pairs: Vec<(usize, usize)> = r.members(mine).into_iter().zip(r.members(foe)).collect();
    for i in 0..r.fighters.len() {
        let sim = r.fighters[i].sim;
        r.sim.figures[sim].men = 99;
    }
    for &(a, b) in &pairs {
        let (a, b) = (r.fighters[a].sim, r.fighters[b].sim);
        r.sim.engage(b, a);
    }
    for &(a, b) in &pairs {
        r.run(20);
        let (a, b) = (r.fighters[a].sim, r.fighters[b].sim);
        assert_eq!(r.sim.figures[a].state, State::Melee);
        (r.sim.figures[b].state, r.sim.figures[b].men) = (State::Dead, 0);
    }
    r.run(100);
    assert_eq!(states(&r, mine), [State::Shooting; 4]);
    let at: Vec<(u8, u8)> = r.members(mine).into_iter().map(|m| (r.fighters[m].x, r.fighters[m].y)).collect();
    assert_eq!(at, [(20, 40), (21, 40), (22, 40), (23, 40)]);
}

/// C452: with no enemy picked by the player, an archer shoots the nearest, so turns on one who comes up beside him; with one picked, he stays on him.
/// Ablations: `filter(|_| !aims)` out of `aim_within`; `shoots_his_pick` out of `touched`.
#[test]
fn an_archer_turns_on_an_enemy_who_comes_up_beside_him_unless_told_whom_to_shoot() {
    for told in [false, true] {
        let mut r = duel(&[(Troop::Archers, 1)], &[(Troop::Peasants, 1), (Troop::Swordsmen, 1)]);
        let (mine, far, near) =
            (unit_of_troop(&r, Troop::Archers), unit_of_troop(&r, Troop::Peasants), unit_of_troop(&r, Troop::Swordsmen));
        put(&mut r, mine, 20, 40);
        put(&mut r, far, 20, 49);
        put(&mut r, near, 70, 70);
        for unit in [far, near] {
            r.units.get_mut(unit).halted = true;
        }
        for i in 0..r.fighters.len() {
            let sim = r.fighters[i].sim;
            r.sim.figures[sim].men = 99;
        }
        let (him, beside) = (r.members(far)[0], r.members(near)[0]);
        let verb = if told { Verb::AttackMove } else { Verb::Stop };
        r.command(ME, &men(&r, &[mine]), verb, (20, 49), told.then_some(him), false).expect("the order is taken");
        r.run(120);
        let archer = r.fighters[r.members(mine)[0]].sim;
        assert_eq!(r.sim.figures[archer].target, Some(r.fighters[him].sim), "told {told}");
        put(&mut r, near, 19, 40);
        r.run(120);
        let want = r.fighters[if told { him } else { beside }].sim;
        let state = if told { State::Idle } else { State::Shooting };
        assert_eq!((r.sim.figures[archer].state, r.sim.figures[archer].target), (state, Some(want)), "told {told}");
    }
}
