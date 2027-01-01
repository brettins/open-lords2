//! C458: a Modern garrison's bows ordered at an enemy outside shoot from inside. Each test names the line whose
//! removal turns it red. Surface 4 and up is the castle: `Formation_SlotIsUsable` (`0x0048A672`).

use super::modern_tests::*;
use super::movement::place;
use super::*;
use crate::siege::{SURFACE_BAILEY, SURFACE_FIELD};

/// Four archers in a yard, x 10 to 20 and y 30 to 40, with a walk out to x 26 along y 30 and 31, open to the field on every
/// side, and a pikeman at `(foe_x, 35)`.
fn yard(foe_x: u8) -> (BattleRunner, usize, usize) {
    let mut r = duel(&[(Troop::Archers, 4)], &[(Troop::Pikemen, 1)]);
    r.siege.is_siege = true;
    for (c, cell) in r.field.cells.iter_mut().enumerate() {
        let (x, y) = (c % DIM, c / DIM);
        let castle = (10..=20).contains(&x) && (30..=40).contains(&y) || (21..=26).contains(&x) && (30..=31).contains(&y);
        cell.surface = if castle { SURFACE_BAILEY } else { SURFACE_FIELD };
    }
    let (mine, foe) = (unit_of_troop(&r, Troop::Archers), unit_of_troop(&r, Troop::Pikemen));
    for (unit, side) in [(mine, SIDE_A), (foe, SIDE_B)] {
        r.units.get_mut(unit).side = side;
        for m in r.members(unit) {
            r.fighters[m].side = side;
        }
    }
    put(&mut r, mine, 11, 35);
    put(&mut r, foe, foe_x, 35);
    let enemy = r.members(foe)[0];
    (r, mine, enemy)
}

fn shoot_at(r: &mut BattleRunner, unit: usize, enemy: usize) {
    let at = (r.fighters[enemy].x, r.fighters[enemy].y);
    assert!(r.command(ME, &men(r, &[unit]), Verb::AttackMove, at, Some(enemy), false).is_some());
}

/// The most men ever outside the yard in `frames`.
fn most_outside(r: &mut BattleRunner, unit: usize, frames: u32) -> usize {
    let mut most = 0;
    for _ in 0..frames {
        r.step();
        let out = r.members(unit).into_iter().filter(|&m| r.field.at(r.fighters[m].x as usize, r.fighters[m].y as usize).surface < SURFACE_BAILEY);
        most = most.max(out.count());
    }
    most
}

fn order_at(r: &mut BattleRunner, unit: usize, enemy: usize) {
    announce(r);
    let at = (r.fighters[enemy].x, r.fighters[enemy].y);
    r.order_with(unit, at.0, at.1, Some(enemy), false, Formation::Keep, false);
}

/// A unit's bows stop 3 cells inside their range, here at 12, `Order_StopShortOfTarget` (`0x00497437`) `[V]`. Ablate `place_inside` in `order_with` and
/// the place is (23, 35), outside; ablate its `keep` test and they stay where they are.
#[test]
fn bows_ordered_at_an_enemy_outside_go_to_the_nearest_place_inside_that_reaches_him() {
    let (mut r, mine, enemy) = yard(35);
    order_at(&mut r, mine, enemy);
    assert_eq!((r.units.get(mine).target_x, r.units.get(mine).target_y), (23, 30), "12 cells from x 35, on the walk");
    let (mut r, mine, enemy) = yard(60);
    let at = (r.units.get(mine).x, r.units.get(mine).y);
    order_at(&mut r, mine, enemy);
    assert_eq!((r.units.get(mine).target_x, r.units.get(mine).target_y), at, "no place inside reaches him");
}

/// C459: each archer looks for his own place. Ablations in `shooting_place`: `kept_in`, and they choose the nearer two cells at (23, 35), which only the
/// field leads to; `may_stand`, and a man who is outside stays there.
#[test]
fn bows_pointed_at_an_enemy_outside_each_find_a_place_inside() {
    let (mut r, mine, enemy) = yard(38);
    for x in 23..=24 {
        r.field.cells[35 * DIM + x].surface = SURFACE_BAILEY;
    }
    shoot_at(&mut r, mine, enemy);
    let sim = r.fighters[enemy].sim;
    for _ in 0..900 {
        assert_eq!(most_outside(&mut r, mine, 1), 0);
        (r.sim.figures[sim].hits, r.sim.figures[sim].men) = (0, 9);
    }
    for m in r.members(mine) {
        assert!(r.is_in_range(m, sim), "{:?}", (r.fighters[m].x, r.fighters[m].y));
    }
    let man = r.members(mine)[0];
    place(&mut r, man, 15, 45);
    r.fighters[man].target = (15, 45);
    r.settle();
    for _ in 0..900 {
        r.step();
        (r.sim.figures[sim].hits, r.sim.figures[sim].men) = (0, 9);
    }
    assert!(r.in_castle(r.fighters[man].y as usize * DIM + r.fighters[man].x as usize));
}

/// Ablate the `attack_move` line in `run_verb` and, the pikeman dead, they walk on to where he stood.
#[test]
fn the_enemy_dead_they_stay_inside() {
    let (mut r, mine, enemy) = yard(35);
    shoot_at(&mut r, mine, enemy);
    let sim = r.fighters[enemy].sim;
    for m in r.members(r.unit_of(enemy)) {
        r.fighters[m].target = (35, 35);
    }
    let mut out = 0;
    while r.sim.figures[sim].is_alive() && r.tick < 6_000 {
        out = out.max(most_outside(&mut r, mine, 1));
    }
    assert!(!r.sim.figures[sim].is_alive(), "they shot him");
    assert_eq!(out.max(most_outside(&mut r, mine, 900)), 0);
}

/// `may_stand`: ablate `is_modern`, the siege, the side or the count of men inside, and one of these is red. Classic keeps the
/// original's pulled-back cell (`BattleUnit_Order` `0x00479E90`, `00470000.c:4376-4386`) `[V]`.
#[test]
fn only_a_modern_garrison_inside_its_castle_is_kept_in() {
    let (mut r, mine, enemy) = yard(35);
    assert!(r.may_stand(mine, 25, 35), "Classic");
    r.order_full(mine, 35, 35, Some(enemy), false, Formation::Keep);
    assert!(r.units.get(mine).target_x > 20, "Classic walks out");
    announce(&mut r);
    assert!(!r.may_stand(mine, 25, 35) && r.may_stand(mine, 15, 35));
    r.siege.is_siege = false;
    assert!(r.may_stand(mine, 25, 35), "a field battle");
    r.siege.is_siege = true;
    r.units.get_mut(mine).side = SIDE_B;
    assert!(r.may_stand(mine, 25, 35), "a besieger");
    r.units.get_mut(mine).side = SIDE_A;
    put(&mut r, mine, 24, 35);
    assert!(r.may_stand(mine, 25, 35), "already outside");
}

/// Move `place_inside` in `order_with` out of its `target` arm and they stay in.
#[test]
fn an_order_to_ground_outside_still_takes_them_out() {
    let (mut r, mine, _) = yard(70);
    r.command(ME, &men(&r, &[mine]), Verb::AttackMove, (30, 35), None, false);
    assert_eq!(most_outside(&mut r, mine, 1_500), 4);
}

/// Ablate the `inside` test in `rect_is_clear` and the row of four ends at x 22; ablate `find_nearby_slot`'s and a man is
/// sent to the enemy's cell, which `Formation_SlotIsUsable` (`0x0048A672`) takes `[V]`.
#[test]
fn a_place_at_the_edge_of_the_castle_gives_no_man_a_cell_outside() {
    for foe in [(70, 35), (21, 34)] {
        let (mut r, mine, enemy) = yard(70);
        let enemy_unit = r.unit_of(enemy);
        put(&mut r, enemy_unit, foe.0, foe.1);
        r.command(ME, &men(&r, &[mine]), Verb::Move, (20, 35), None, false);
        r.reform_unit(mine);
        for m in r.members(mine) {
            let (x, y) = r.fighters[m].target;
            assert!(r.may_stand(mine, x as i32, y as i32), "sent to ({x}, {y}), enemy at {foe:?}");
        }
    }
}

/// The straight way to the walk's end crosses the field. Ablate `leaves_castle` in `enter_cell`
/// and men step out; ablate `keeps_to_castle` in `request_path_with` and their routes lead out, so they never arrive.
#[test]
fn men_sent_from_one_part_of_the_castle_to_another_go_no_way_round_outside() {
    let (mut r, mine, _) = yard(70);
    put(&mut r, mine, 15, 39);
    r.command(ME, &men(&r, &[mine]), Verb::Move, (25, 30), None, false);
    assert_eq!(most_outside(&mut r, mine, 2_500), 0);
    for m in r.members(mine) {
        assert_eq!((r.fighters[m].x, r.fighters[m].y), r.fighters[m].target, "he arrived");
    }
}

/// Ablate `leaves_castle` in `side_step_cell_is_free`, and a man blocked by a comrade steps out of the castle
/// (`FUN_004904EC` `0x004904EC` tries every way round a man of his own side `[V]`).
#[test]
fn a_man_sent_to_a_place_inside_does_not_side_step_out() {
    let (mut r, mine, _) = yard(70);
    announce(&mut r);
    put(&mut r, mine, 17, 36);
    let man = r.members(mine)[3];
    assert_eq!((r.fighters[man].x, r.fighters[man].y), (20, 36));
    r.fighters[man].target = (25, 30);
    assert!(!r.side_step_cell_is_free(man, 21, 35) && r.side_step_cell_is_free(man, 20, 35));
    r.fighters[man].target = (30, 35);
    assert!(r.side_step_cell_is_free(man, 21, 35), "sent outside");
}

/// Two men on the walk and two in the yard, whose middle is outside. Ablate `place_inside`'s `middle` for the unit's own
/// place and they walk out to it.
#[test]
fn spread_out_men_whom_no_place_inside_serves_stay_inside() {
    let (mut r, mine, enemy) = yard(70);
    let cells = [(26, 30), (25, 30), (20, 36), (20, 37)];
    for (m, (x, y)) in r.members(mine).into_iter().zip(cells) {
        crate::runner::movement::place(&mut r, m, x, y);
        r.fighters[m].target = (x, y);
    }
    r.settle();
    assert!(r.field.at(r.units.get(mine).x as usize, r.units.get(mine).y as usize).surface < SURFACE_BAILEY, "the middle is outside");
    shoot_at(&mut r, mine, enemy);
    assert_eq!(most_outside(&mut r, mine, 900), 0);
}

/// Ablate `leaves_castle` in `friendly_step`: `BattleMen_SwapPlaces` (`0x0049005F`) puts him where his comrade stands, outside `[V]`.
#[test]
fn a_man_sent_to_a_place_inside_does_not_swap_with_a_comrade_outside() {
    for (target, inside) in [((25, 30), true), ((30, 35), false)] {
        let (mut r, mine, _) = yard(70);
        announce(&mut r);
        put(&mut r, mine, 18, 36);
        let men = r.members(mine);
        let (man, mate) = (men[2], men[3]);
        assert_eq!((r.fighters[man].x, r.fighters[mate].x), (20, 21));
        (r.fighters[man].target, r.fighters[mate].target) = (target, (12, 36));
        r.fighters[mate].delay = 5;
        r.friendly_step(man, mate, 36 * DIM + 21);
        assert_eq!(r.fighters[man].x == 20, inside, "sent to {target:?}");
    }
}

/// The yard's corner: two units whose middle, or one unit whose own, is the field at (23, 33).
fn round_the_corner(troops: &[(Troop, u16)]) -> (BattleRunner, Vec<usize>) {
    let (yard, _, _) = yard(60);
    let mut r = duel(troops, &[(Troop::Pikemen, 1)]);
    r.siege.is_siege = true;
    r.field = yard.field;
    let units: Vec<usize> = (1..=MAX_UNITS).filter(|&u| r.units.get(u).is_live() && r.units.get(u).owner == ME).collect();
    let all: Vec<usize> = units.iter().flat_map(|&u| r.members(u)).collect();
    for (k, &m) in all.iter().enumerate() {
        let (x, y) = if k < all.len() / 2 { (20, 35 + k as u8) } else { (26, 30 + (k - all.len() / 2) as u8 % 2) };
        place(&mut r, m, x, y);
        r.fighters[m].side = SIDE_A;
    }
    for &u in &units {
        r.units.get_mut(u).side = SIDE_A;
    }
    r.settle();
    (r, units)
}

/// Ablate `stop_inside` in `command`: the block, and the lone unit, are sent to the field between their men. Give it `&[unit]`
/// for the block: its units stop apart.
#[test]
fn stop_and_hold_keep_a_garrison_inside_where_the_wall_bends_in() {
    for troops in [&[(Troop::Archers, 2), (Troop::Crossbowmen, 2)][..], &[(Troop::Archers, 4)][..]] {
        for verb in [Verb::Stop, Verb::Hold] {
            let (mut r, units) = round_the_corner(troops);
            let men = men(&r, &units);
            for &u in &units {
                let u = r.units.get_mut(u);
                (u.target_x, u.target_y) = (15, 35);
            }
            assert!(r.command(ME, &men, verb, (0, 0), None, false).is_some());
            for &u in &units {
                let (x, y) = r.unit_dest(u);
                assert!(r.in_castle(y as usize * DIM + x as usize), "{verb:?}: unit {u} is sent to ({x}, {y})");
                assert_eq!((x, y), r.unit_dest(units[0]), "one block");
            }
        }
    }
}

/// Ablate `stop_inside` in `engage` (`due`) or in `stand_down`: the fight over, the unit's place is on the field between its men.
#[test]
fn a_garrison_unit_round_a_corner_reforms_inside() {
    for due in [true, false] {
        let (mut r, units) = round_the_corner(&[(Troop::Archers, 4)]);
        r.modern.realms = 1 << ME;
        r.modern.modes[units[0]].engaged = true;
        r.units.get_mut(units[0]).reform_gate = due;
        r.engage(units[0]);
        assert!(!r.modern.modes[units[0]].engaged);
        let (x, y) = r.unit_dest(units[0]);
        assert!(r.in_castle(y as usize * DIM + x as usize), "({x}, {y})");
    }
}

/// The yard's left wall at x 9, field beyond it: a click on it is a click on the castle. Ablate `inside_the_wall` in `command`
/// and their place stays the wall's own cell.
#[test]
fn men_sent_at_their_own_wall_go_to_the_nearest_place_inside() {
    for verb in [Verb::Move, Verb::AttackMove] {
        let (mut r, mine, _) = yard(60);
        for y in 30..=40 {
            let wall = &mut r.field.cells[y * DIM + 9];
            (wall.surface, wall.flags) = (SURFACE_BAILEY, 0x10);
        }
        put(&mut r, mine, 15, 35);
        assert!(r.command(ME, &men(&r, &[mine]), verb, (9, 36), None, false).is_some());
        assert_eq!(r.unit_dest(mine), (10, 36));
        assert_eq!(most_outside(&mut r, mine, 400), 0);
    }
}
