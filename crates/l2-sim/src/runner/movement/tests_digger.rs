//! How a man filling the moat (state 9) finds his ditch and his way to it, and how a siege tower is aimed at its wall.

use crate::figure::State;
use crate::runner::movement::place;
use crate::runner::*;
use crate::siege::{SURFACE_RAMPART_WALK, SURFACE_WATER};
use crate::terrain::flag;
use crate::Troop;

fn cell(x: usize, y: usize) -> usize {
    y * DIM + x
}

fn wet(r: &mut BattleRunner, x: usize, y: usize) {
    r.field.cells[cell(x, y)].surface = SURFACE_WATER;
    r.field.cells[cell(x, y)].flags |= flag::IMPASSABLE;
    r.sync_cell(cell(x, y));
}

fn digger() -> (BattleRunner, usize) {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Peasants, 1)], &[(Troop::Pikemen, 1)]);
    let man = r.fighters.iter().position(|f| f.troop == Troop::Peasants).unwrap();
    place(&mut r, man, 20, 20);
    let sim = r.fighters[man].sim;
    r.sim.figures[sim].state = State::FillingMoat;
    (r, man)
}

/// `Siege_FindCellSurface2` (`0x00496768`) keeps the last of equal cells. Ablation: `d <= b` to `d < b` in `nearest_in_box`.
#[test]
fn a_digger_takes_the_last_of_two_ditch_cells_as_near() {
    let (mut r, man) = digger();
    wet(&mut r, 17, 20);
    wet(&mut r, 23, 20);
    r.fighters[man].target = (20, 25);
    r.fill_moat_tick(man);
    assert_eq!(r.fighters[man].target, (23, 20));
}

/// `BattleMan_StateFillMoat` (`0x00483FE1`) calls `FUN_004927FA` when the step failed within 5 cells of the target.
/// Ablation: the `aim_at_water` call in `step_one`; he keeps the ditch cell he cannot reach.
#[test]
fn a_refused_digger_near_his_ditch_cell_looks_for_the_nearest_again() {
    for (target, want) in [((20, 24), (22, 20)), ((20, 25), (20, 25))] {
        let (mut r, man) = digger();
        wet(&mut r, 22, 20);
        wet(&mut r, target.0, target.1);
        let wall = cell(20, 21);
        r.field.cells[wall].flags |= flag::IMPASSABLE;
        r.sync_cell(wall);
        r.fighters[man].target = (target.0 as u8, target.1 as u8);
        r.step_one(man);
        assert_eq!(r.fighters[man].target, want, "ordered at {target:?}");
    }
}

/// `BattleMan_Step` answers 0 when a man meets an enemy (`00480000.c:6476-6498`); `BattleMan_StateFillMoat` then looks
/// for ditch again under 5 cells from his target. Ablation: the `aim_at_water` call beside `engage` in `step_one` (the pikeman) and the one in
/// `step_at_enemy` (the pot and the catapult).
#[test]
fn a_digger_who_meets_an_enemy_near_his_ditch_cell_looks_for_the_nearest_again() {
    for foe in [Troop::Pikemen, Troop::Oil, Troop::Catapults] {
        for (target, want) in [((20, 24), (22, 20)), ((20, 25), (20, 25))] {
            let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Peasants, 1)], &[(foe, 1)]);
            let man = r.fighters.iter().position(|f| f.troop == Troop::Peasants).unwrap();
            let other = r.fighters.iter().position(|f| f.troop == foe).unwrap();
            place(&mut r, man, 20, 20);
            place(&mut r, other, 20, 21);
            wet(&mut r, 22, 20);
            wet(&mut r, target.0, target.1);
            let sim = r.fighters[man].sim;
            r.sim.figures[sim].state = State::FillingMoat;
            r.fighters[man].target = (target.0 as u8, target.1 as u8);
            r.step_one(man);
            assert_eq!(r.sim.figures[sim].state, State::Melee, "{foe:?}");
            assert_eq!(r.fighters[man].target, want, "{foe:?}, ordered at {target:?}");
        }
    }
}

/// `BattleMan_Step` (`00480000.c:6520-6524`) asks `Path_SearchSiege` in state 9. Ablation: `digging` to `false` in
/// `request_path_with`; the ditch cell is then blocked ground and the route ends beside the wall.
#[test]
fn a_digger_is_routed_over_ground_that_stops_other_men() {
    let (mut r, man) = digger();
    wet(&mut r, 20, 12);
    for x in 0..DIM {
        r.field.cells[cell(x, 16)].flags |= flag::IMPASSABLE;
        r.sync_cell(cell(x, 16));
    }
    r.fighters[man].target = (20, 12);
    r.request_path_with(man, false);
    let path = &r.fighters[man].path;
    assert_eq!(path.first().map(|p| (p.x, p.y)), Some((20, 12)), "the route ends on the ditch cell");
    assert!(path.iter().any(|p| p.y == 16), "it crosses the wall's row");
}

/// `Path_Extract` (`0x00472392`) answers 150 for the next cell: no route, and `barred` stays. Ablation: the
/// `chebyshev(start, dest) < 2` arm in `request_path_with`; he is handed a one-cell route.
#[test]
fn a_digger_beside_his_ditch_cell_is_given_no_route() {
    let (mut r, man) = digger();
    wet(&mut r, 20, 19);
    r.fighters[man].target = (20, 19);
    for friend_on_it in [false, true] {
        let other = r.fighters.iter().position(|f| f.troop == Troop::Pikemen).unwrap();
        if friend_on_it {
            r.fighters[other].side = r.fighters[man].side;
            place(&mut r, other, 20, 19);
        }
        r.request_path_with(man, false);
        r.fighters[man].hold = 0;
        assert!(r.fighters[man].path.is_empty());
        assert_eq!(r.fighters[man].barred, 0, "a friend on it: {friend_on_it}");
    }
}

/// `BattleMan_StateFillMoat` (`0x00483FE1`): fifteen loads of 101 frames, then `Moat_Fill` on the next. Ablation: `<` to `<=` before `MOAT_FILL_STEPS`.
#[test]
fn one_digger_fills_his_cell_on_the_frame_after_fifteen_loads() {
    let (mut r, man) = digger();
    wet(&mut r, 21, 20);
    r.fighters[man].moat_cell = Some(cell(21, 20) as _);
    let sim = r.fighters[man].sim;
    r.sim.figures[sim].owner_is_human = true;
    let frames = (1..=2_000).find(|_| {
        r.fill_moat_tick(man);
        r.field.cells[cell(21, 20)].surface != SURFACE_WATER
    });
    assert_eq!(frames, Some(15 * 101 + 1));
}

/// A spent route is a failed step too (`00480000.c:6599-6606`). Ablation: the `aim_at_water` call in the `spent` arm.
#[test]
fn a_digger_whose_route_runs_out_near_his_ditch_cell_looks_again() {
    let (mut r, man) = digger();
    wet(&mut r, 22, 20);
    wet(&mut r, 20, 24);
    r.fighters[man].target = (20, 24);
    r.fighters[man].route_spent = true;
    r.step_one(man);
    assert_eq!(r.fighters[man].target, (22, 20));
}

/// `Path_Extract` (`0x00472392`) answers 150, not 0, where no neighbour is within one level, up or down: no route, and
/// `barred` stays. Ablation: an `else` arm that adds 1 to `barred`, in `request_path_with`; `step_allowed` in `extract`.
#[test]
fn a_digger_whose_way_is_a_cliff_gets_no_route_and_is_not_barred() {
    for row in [16, 20] {
        let (mut r, man) = digger();
        wet(&mut r, 20, 12);
        for x in 0..DIM {
            r.field.cells[cell(x, row)].elevation = 5;
        }
        r.fighters[man].target = (20, 12);
        r.request_path_with(man, false);
        assert!(r.fighters[man].path.is_empty(), "row {row}");
        assert_eq!((r.fighters[man].barred, r.fighters[man].delay), (0, 100), "row {row}");
    }
}

/// `BattleUnit_Reform` (`0x0048970E`): past an approach score of 6 a tower goes at the unit's own target cell, else at a
/// slot near it. Ablation: the category 6 arm in `reform_unit`.
#[test]
fn a_siege_tower_is_sent_at_the_wall_cell_once_the_approach_scores_seven() {
    for (score, direct) in [(6, false), (7, true)] {
        let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Pikemen, 1)], &[(Troop::SiegeTowers, 1)]);
        let tower = r.fighters.iter().position(|f| f.troop == Troop::SiegeTowers).unwrap();
        place(&mut r, tower, 20, 30);
        let wall = cell(20, 12);
        r.field.cells[wall].surface = SURFACE_RAMPART_WALK;
        r.field.cells[wall].elevation = 2;
        r.field.cells[wall].flags |= flag::BLOCKED;
        r.sync_cell(wall);
        let unit = r.unit_of(tower);
        r.units.get_mut(unit).target_x = 20;
        r.units.get_mut(unit).target_y = 12;
        r.units.get_mut(unit).reform_gate = true;
        r.ai.approach_score = score;
        let before = r.fighters[tower].target;
        r.reform_unit(unit);
        let got = r.fighters[tower].target;
        assert_eq!(got == (20, 12), direct, "score {score}: {before:?} to {got:?}");
    }
}

/// `Formation_SendFigure` (`0x00489B8D`, `00480000.c:3921-3923`) zeroes `+0x18F`, `+0x18E` and `+0x190`: a man sent back to the moat
/// walks to it. Ablation: `f.moat_cell = None` in `send_figure`; he shovels at (21, 20) from ten cells off.
#[test]
fn a_digger_ordered_again_forgets_the_moat_cell_he_left() {
    for water in [true, false] {
        let (mut r, man) = digger();
        wet(&mut r, 21, 20);
        (r.fighters[man].moat_cell, r.fighters[man].moat_load) = (Some(cell(21, 20) as _), 40);
        let sim = r.fighters[man].sim;
        r.sim.figures[sim].state = State::Idle;
        place(&mut r, man, 20, 30);
        let unit = r.unit_of(man);
        r.send_figure(unit, man, 21, 20, water);
        assert_eq!((r.fighters[man].moat_cell, r.fighters[man].moat_load), (None, 0), "water {water}");
        r.step_one(man);
        assert_ne!(r.fighters[man].anim, Motion::Shovelling, "water {water}");
    }
}

/// [D] C462. A man in another state keeps his cell, or a resync (`l2-game` `net/resync.rs`) would change a battle the host plays on.
/// Ablation: the `FillingMoat` loop in `BattleRunner::decode`, and its state filter.
#[test]
fn a_loaded_digger_keeps_his_moat_cell_only_beside_it() {
    use l2_net::{Canonical, Decode, Reader};
    for (y, state, kept) in
        [(20, State::FillingMoat, true), (22, State::FillingMoat, false), (22, State::Chasing, true)]
    {
        for anim in [Motion::Shovelling, Motion::Idle] {
            let (mut r, man) = digger();
            place(&mut r, man, 20, y);
            (r.fighters[man].moat_cell, r.fighters[man].moat_load) = (Some(cell(21, 20) as _), 40);
            r.fighters[man].anim = anim;
            let sim = r.fighters[man].sim;
            r.sim.figures[sim].state = state;
            let bytes = Canonical::bytes_of(&r);
            let back = BattleRunner::decode(&mut Reader::new(&bytes)).unwrap();
            let f = &back.fighters[man];
            let want = if kept { (Some(cell(21, 20) as u32), 40) } else { (None, 0) };
            assert_eq!((f.moat_cell, f.moat_load), want, "row {y}, {state:?}, {anim:?}");
            assert_eq!(Canonical::bytes_of(&back) == bytes, kept, "row {y}, {state:?}, {anim:?}");
        }
    }
}
