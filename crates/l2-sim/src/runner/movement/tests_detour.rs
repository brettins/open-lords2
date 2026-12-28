//! `Path_DetourTooLong` (`0x00472227`) over a castle's step costs, `Path_BuildStepCost` (`0x00471DA6`).

use crate::runner::movement::place;
use crate::runner::*;
use crate::siege::{SiegeState, FLAG_WALL};
use crate::Troop;

/// A player's besieger, two walls across his way at 100 a cell; where he is bound after he asks for a route.
fn bound_for(modern: bool) -> (u8, u8) {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Pikemen, 1)], &[(Troop::Swordsmen, 1)]);
    r.siege = SiegeState::castle(2);
    for y in [20, 22] {
        for x in 0..DIM {
            r.field.cells[y * DIM + x].flags = FLAG_WALL;
            r.sync_cell(y * DIM + x);
        }
    }
    let man = (0..r.fighters.len()).find(|&i| r.fighters[i].side == SIDE_B).unwrap();
    place(&mut r, man, 30, 18);
    r.fighters[man].target = (30, 25);
    let figure = &mut r.sim.figures[r.fighters[man].sim];
    figure.owner_is_human = true;
    r.modern.realms = if modern { 1 << figure.owner } else { 0 };
    r.request_path_with(man, false);
    r.fighters[man].target
}

/// Over 150 and over five times the straight line, `BattleMan_Step` (`00480000.c:6525-6529`) makes his own cell his
/// target. Ablation: `grid.step_cost = ` in `request_path_with`; he keeps (30, 25).
#[test]
fn a_classic_besieger_stands_down_before_two_shut_walls() {
    assert_eq!(bound_for(false), (30, 18));
}

/// `[D]` CNEW-walk. Ablation: `!keeps_order &&` in `request_path_with`; he stands down.
#[test]
fn a_modern_besieger_keeps_his_order_before_two_shut_walls() {
    assert_eq!(bound_for(true), (30, 25));
}
