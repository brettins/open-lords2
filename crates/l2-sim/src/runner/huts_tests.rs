//! Castle huts and their fire: the original's rules, and what C442 changes for a Modern besieger.
//! Each test names the line whose removal turns it red.

use super::modern_tests::*;
use super::movement::place;
use super::*;
use crate::fire::{SURFACE_BRIDGE, SURFACE_BURNING};
use crate::terrain::flag;

/// The hut's north-west cell; it is 3 x 3.
const HUT: (u8, u8) = (30, 40);

fn cell(x: u8, y: u8) -> usize {
    y as usize * DIM + x as usize
}

fn hut_at(r: &mut BattleRunner, x: u8, y: u8) {
    for (dx, dy) in (0..9).map(|k| (k % 3, k / 3)) {
        let c = cell(x + dx, y + dy);
        r.field.cells[c].surface = SURFACE_BRIDGE;
        r.field.cells[c].elevation = 2;
        r.field.cells[c].flags = flag::IMPASSABLE;
        r.sync_cell(c);
    }
}

fn beside_a_hut() -> (BattleRunner, usize) {
    let mut r = duel(&[(Troop::Swordsmen, 4)], &[(Troop::Pikemen, 4)]);
    r.siege.is_siege = true;
    let (mine, foe) = (unit_of_troop(&r, Troop::Swordsmen), unit_of_troop(&r, Troop::Pikemen));
    hut_at(&mut r, HUT.0, HUT.1);
    put(&mut r, mine, 20, 40);
    put(&mut r, foe, 70, 5);
    r.units.get_mut(mine).side = SIDE_B;
    for m in r.members(mine) {
        r.fighters[m].side = SIDE_B;
    }
    (r, mine)
}

fn standing(r: &BattleRunner) -> usize {
    r.field.cells.iter().filter(|c| c.surface == SURFACE_BRIDGE).count()
}

/// Steps on which a living man of `unit` stood in fire.
fn run_counting_burns(r: &mut BattleRunner, unit: usize, frames: u32) -> usize {
    let mut burnt = 0;
    for _ in 0..frames {
        r.step();
        let at = |m: usize| cell(r.fighters[m].x, r.fighters[m].y);
        burnt += r.members(unit).into_iter().filter(|&m| r.field.cells[at(m)].surface == SURFACE_BURNING).count();
    }
    burnt
}

fn man_at(r: &mut BattleRunner, unit: usize, at: (u8, u8), target: (u8, u8)) -> usize {
    let man = r.members(unit)[0];
    place(r, man, at.0, at.1);
    r.fighters[man].target = target;
    man
}

/// `Cell_TryEnter` (`0x00490A44`, `00490000.c:274`), from `FUN_004904EC`'s side-step.
/// Ablate `self.step_lights` in `side_step`: the man beside his target tries the hut's cells and none burns.
#[test]
fn a_classic_man_side_stepping_past_a_hut_sets_it_alight() {
    let (mut r, mine) = beside_a_hut();
    let man = man_at(&mut r, mine, (29, 39), (30, 39));
    let comrade = r.members(mine)[1];
    place(&mut r, comrade, 30, 39);
    r.refuse_step(man, cell(30, 39));
    assert_eq!(standing(&r), 0, "NE is free but SE, the hut, is asked before N");
}

/// `FUN_00485675` (`0x00485675`) rebuilds no path map. Ablate `fires_on_route` in `request_path_with`: the
/// route runs through the burning hut.
#[test]
fn a_classic_route_goes_round_a_burning_hut() {
    let (mut r, mine) = beside_a_hut();
    let man = man_at(&mut r, mine, (27, 41), (36, 41));
    r.bridge_fire_at(HUT.0 as i32, HUT.1 as i32);
    r.request_path(man);
    let hut = |p: &Pos| (30..33).contains(&p.x) && (40..43).contains(&p.y);
    assert!(!r.fighters[man].path.is_empty() && !r.fighters[man].path.iter().any(hut));
    assert!(!r.shuns_fire(man, cell(30, 41)), "but he walks straight into it: no test of fire in 0x00490A44");
}

/// Ablate `!(self.siege.is_siege && self.is_modern(..))` in `step_lights`: the Modern unit burns the hut it passes.
#[test]
fn a_modern_unit_passes_a_hut_and_a_classic_one_burns_it() {
    for modern in [false, true] {
        let (mut r, mine) = beside_a_hut();
        if modern {
            r.command(ME, &men(&r, &[mine]), Verb::Move, (40, 41), None, false).unwrap();
        } else {
            r.order_unit(mine, 40, 41);
        }
        let burnt = run_counting_burns(&mut r, mine, 1_200);
        assert_eq!(standing(&r), if modern { 9 } else { 0 }, "modern {modern}");
        assert!(!modern || burnt == 0);
        assert!(r.members(mine).iter().all(|&m| r.fighters[m].x > 33), "modern {modern}: past it");
    }
}

/// Ablate `|| hut` in `run_verb`, or the `burn_ordered_huts` call: the hut stands. Ablate `level` in
/// `find_nearby_slot`: nobody walks up to it.
#[test]
fn a_modern_order_at_a_hut_burns_that_hut_and_nobody_stands_in_the_fire() {
    for verb in [Verb::Move, Verb::AttackMove] {
        let (mut r, mine) = beside_a_hut();
        hut_at(&mut r, HUT.0, 50);
        r.command(ME, &men(&r, &[mine]), verb, (HUT.0 + 1, HUT.1 + 1), None, false).unwrap();
        assert_eq!(run_counting_burns(&mut r, mine, 1_200), 0, "{verb:?}");
        assert_eq!(standing(&r), 9, "{verb:?}: the other hut");
        assert!(r.modern.modes[mine].attack_move.is_none(), "{verb:?}: the order is done");
    }
}

fn two_units() -> (BattleRunner, [usize; 2]) {
    swordsmen_and(Troop::Catapults, 1)
}

fn swordsmen_and(troop: Troop, n: u16) -> (BattleRunner, [usize; 2]) {
    let mut r = duel(&[(Troop::Swordsmen, 4), (troop, n)], &[(Troop::Pikemen, 4)]);
    r.siege.is_siege = true;
    let mine = [unit_of_troop(&r, Troop::Swordsmen), unit_of_troop(&r, troop)];
    let foe = unit_of_troop(&r, Troop::Pikemen);
    put(&mut r, foe, 70, 5);
    for (unit, y) in mine.into_iter().zip([36, 46]) {
        put(&mut r, unit, 20, y);
        r.units.get_mut(unit).side = SIDE_B;
        for m in r.members(unit) {
            r.fighters[m].side = SIDE_B;
        }
    }
    (r, mine)
}

/// Only engines get a place apart from the click (C437). Ablate `off_the_huts` in `command`: the catapult's is the hut,
/// and it holds an order to burn it.
#[test]
fn a_place_in_a_group_that_falls_on_a_hut_is_no_order_to_burn_it() {
    let (mut r, mine) = two_units();
    let (x, y) = r.group_dests(&mine, (40, 41), None)[1];
    assert_ne!((x, y), (40, 41));
    hut_at(&mut r, x - 1, y - 1);
    r.command(ME, &men(&r, &mine), Verb::Move, (40, 41), None, false).unwrap();
    assert!(mine.iter().all(|&u| r.ordered_hut(u).is_none()));
    run_counting_burns(&mut r, mine[0], 1_200);
    assert_eq!(standing(&r), 9);
}

/// Ablate `|| self.is_hut` in `group_dests`: the catapult lines up behind the men, off the hut. Ablate `order_unit` in
/// `burn_ordered_huts`: the second still has the first's order.
#[test]
fn two_units_sent_at_one_hut_burn_it_and_both_stop() {
    let (mut r, mine) = two_units();
    hut_at(&mut r, HUT.0, HUT.1);
    r.command(ME, &men(&r, &mine), Verb::Move, (HUT.0 + 1, HUT.1 + 1), None, false).unwrap();
    assert!(mine.iter().all(|&u| r.ordered_hut(u).is_some()));
    put(&mut r, mine[1], 8, 60);
    while standing(&r) > 0 {
        r.step();
        assert!(r.tick < 1_200);
    }
    assert!(mine.iter().all(|&u| r.modern.modes[u].attack_move.is_none()));
    (0..=crate::unit::REFORM_ON_ORDER).for_each(|_| r.step());
    let late = r.units.get(mine[1]);
    let near = |t: (u8, u8)| crate::unit::chebyshev(late.x as i16, late.y as i16, t.0 as i16, t.1 as i16) < 5;
    assert!(r.members(mine[1]).iter().all(|&m| near(r.fighters[m].target)));
}

/// Ablate `self.gather(u, &group, None)` in `stopping_places`: each unit stops round its own middle. Ablate `<= GATHER`
/// there: the units far behind move the middle away from the rest. Ablate `burns_men` in `block_slots`: a man's place is in the fire.
#[test]
fn a_block_that_burns_a_hut_stops_as_one_block_out_of_the_fire() {
    let mut r = duel(&[(Troop::Swordsmen, 48)], &[(Troop::Pikemen, 4)]);
    r.siege.is_siege = true;
    let mine: Vec<usize> = (1..=MAX_UNITS).filter(|&u| r.units.get(u).is_live() && r.units.get(u).owner == ME).collect();
    let foe = unit_of_troop(&r, Troop::Pikemen);
    put(&mut r, foe, 70, 5);
    for (k, &unit) in mine.iter().enumerate() {
        put(&mut r, unit, 20, if k < mine.len() / 2 { 36 + 3 * k as u8 } else { 75 });
        r.units.get_mut(unit).side = SIDE_B;
        for m in r.members(unit) {
            r.fighters[m].side = SIDE_B;
        }
    }
    hut_at(&mut r, HUT.0, HUT.1);
    r.command(ME, &men(&r, &mine), Verb::Move, (HUT.0 + 1, HUT.1 + 1), None, false).unwrap();
    while standing(&r) > 0 {
        r.step();
        assert!(r.tick < 1_200);
    }
    let near = &mine[..mine.len() / 2];
    assert!(near.len() > 1, "{}", mine.len());
    assert!(near.iter().all(|&u| r.block_units(u).is_some()));
    (0..=crate::unit::REFORM_ON_ORDER).for_each(|_| r.step());
    for m in mine.iter().flat_map(|&u| r.members(u)) {
        let (x, y) = r.fighters[m].target;
        assert!(!fire::burns_men(r.field.cells[cell(x, y)].surface), "{x},{y}");
    }
}

/// Ablate `forget_hut` in `charge_all` or in `command`: the hut order outlives the charge or the merge.
#[test]
fn a_charge_or_a_merge_ends_an_order_at_a_hut() {
    let (mut r, mine) = beside_a_hut();
    r.command(ME, &men(&r, &[mine]), Verb::Move, (HUT.0 + 1, HUT.1 + 1), None, false).unwrap();
    r.charge_all(ME);
    assert_eq!(r.ordered_hut(mine), None);

    let (mut r, mine) = beside_a_hut();
    r.command(ME, &men(&r, &[mine]), Verb::Move, (HUT.0 + 1, HUT.1 + 1), None, false).unwrap();
    let made = r.command(ME, &men(&r, &[mine]), Verb::Merge, (0, 0), None, false).unwrap();
    assert_eq!(r.ordered_hut(made), None);
}

/// Ablate the second surface test in `enter`: the hut's cell is lit twice, and the later fire puts surface 10 back.
#[test]
fn a_hut_lit_by_the_side_step_is_not_lit_again() {
    let (mut r, mine) = beside_a_hut();
    let man = man_at(&mut r, mine, (29, 41), (30, 41));
    r.enter(man, Pos::new(30, 41));
    assert_eq!(standing(&r), 0);
    assert_eq!(r.missiles.iter().filter(|(_, m)| (m.cell_x, m.cell_y) == (30, 41)).count(), 1);
}

/// Ablate either `shuns_fire` in the swap arm of `friendly_step`: one of the two is put in the fire.
#[test]
fn modern_men_do_not_trade_places_into_fire() {
    for alight in [50, 51] {
        let (mut r, mine) = beside_a_hut();
        announce(&mut r);
        let man = man_at(&mut r, mine, (50, 40), (55, 40));
        let comrade = r.members(mine)[1];
        place(&mut r, comrade, 51, 40);
        // Waiting on his way, so `trade_places` leaves the two to the swap.
        r.fighters[comrade].target = (51, 45);
        r.fighters[comrade].delay = 50;
        fire::ignite(&mut r.field, &mut r.missiles, alight, 40, 0, r.ai.quirks);
        r.enter(man, Pos::new(51, 40));
        assert_eq!((r.fighters[comrade].x, r.fighters[comrade].y), (51, 40), "fire at {alight}");
    }
}

/// Ablate `self.shuns_fire` in `enter_cell`: he walks into it. Ablate the `barred` guard in `request_path_with`: four
/// searches fail in the 640 frames the fire burns, and he asks for no route again (`00480000.c:6510`).
#[test]
fn a_modern_man_shut_in_by_fire_waits_and_then_goes_on() {
    let (mut r, mine) = beside_a_hut();
    announce(&mut r);
    let man = man_at(&mut r, mine, (50, 40), (60, 40));
    for y in [33, 36, 39, 42, 45] {
        hut_at(&mut r, 51, y);
    }
    for (x, y) in (49..=50).flat_map(|x| (39..=41).map(move |y| (x, y))) {
        if (x, y) != (50, 40) {
            fire::ignite(&mut r.field, &mut r.missiles, x, y, 0, r.ai.quirks);
        }
    }
    let mut far = 0;
    for frame in 0..2_500 {
        r.step_one(man);
        r.update_missiles();
        r.tick += 1;
        far = r.fighters[man].x;
        assert!(frame > 600 || far == 50, "frame {frame}: at {far}");
    }
    assert_eq!(far, 60);
}

/// C442 with C437: two units sent at a hut, then charged, do not walk back to it when the fight ends. Ablate `!hut` in `engage`.
#[test]
fn units_charged_off_a_hut_do_not_go_back_to_it() {
    let (mut r, mine) = swordsmen_and(Troop::Macemen, 4);
    hut_at(&mut r, HUT.0, HUT.1);
    r.command(ME, &men(&r, &mine), Verb::AttackMove, (HUT.0 + 1, HUT.1 + 1), None, false).unwrap();
    r.charge_all(ME);
    for &u in &mine {
        r.modern.modes[u].engaged = true;
    }
    r.step();
    for &u in &mine {
        let (x, y) = r.unit_dest(u);
        assert!(!r.is_hut(cell(x as u8, y as u8)), "unit {u} is sent back to ({x}, {y})");
    }
}
