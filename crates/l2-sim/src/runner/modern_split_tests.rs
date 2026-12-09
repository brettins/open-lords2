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

/// Every man sent off alone, one after another: an emptied unit's slot is free again
/// (`BattleUnits_RebuildFromFigures`, 00480000.c:3533), so the 80 slots outlast the figures.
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

/// Ablate the `recentre` in `units_of_men`: the new unit stands at (0, 0) for `group_dests`, the box
/// reaches the corner, and both units are sent off the far way.
#[test]
fn a_man_ordered_with_another_unit_keeps_his_place_beside_it() {
    let mut r = duel(&[(Troop::Swordsmen, 16), (Troop::Pikemen, 4)], &[(Troop::Peasants, 1)]);
    let (a, b) = (unit_of_troop(&r, Troop::Swordsmen), unit_of_troop(&r, Troop::Pikemen));
    put(&mut r, a, 20, 40);
    put(&mut r, b, 26, 40);
    let man = r.members(a)[0];
    let mut named = men(&r, &[b]);
    named.push(man as u8);
    r.command(ME, &named, Verb::Move, (60, 60), None, false);
    let made = r.unit_of(man);
    let gap = (r.units.get(b).target_x - r.units.get(made).target_x).abs();
    assert!(made != a && (4..=8).contains(&gap), "six cells apart before, {gap} after");
}
