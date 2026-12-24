//! A route is planned around a parked engine's eight neighbours: `Path_BuildBlockedMap` (`0x00471F45`).

use crate::runner::movement::place;
use crate::runner::*;
use crate::Troop;

fn ram_and_man() -> (BattleRunner, usize, usize) {
    let mut r = BattleRunner::deploy(
        blank_field(),
        &[(Troop::BatteringRams, 1), (Troop::Swordsmen, 1)],
        &[(Troop::Pikemen, 1)],
    );
    let find = |t: Troop| r.fighters.iter().position(|f| f.troop == t).unwrap();
    let (ram, man) = (find(Troop::BatteringRams), find(Troop::Swordsmen));
    place(&mut r, ram, 20, 20);
    (r, ram, man)
}

/// `00470000.c:886-950` writes 998 on the engine's eight neighbours for every figure's search. Ablation:
/// the `occupy_around_engine` loop in `request_path_with`; the route then crosses the ram's 3 x 3 (#395).
#[test]
fn a_route_keeps_out_of_a_parked_rams_three_by_three() {
    let (mut r, _, man) = ram_and_man();
    place(&mut r, man, 20, 23);
    r.fighters[man].target = (20, 12);
    r.request_path_with(man, false);
    let path = &r.fighters[man].path;
    assert!(!path.is_empty(), "a way round exists");
    for p in path {
        assert!(p.x.abs_diff(20) > 1 || p.y.abs_diff(20) > 1, "({}, {}) is beside the ram", p.x, p.y);
    }
}

/// The cell a man stands on is his start whoever is beside him: a man already inside the 3 x 3 is routed out.
/// Ablation: `cost[si] = 1` in `Grid::walk_line`; the start cell keeps its 998 and the route comes back empty.
#[test]
fn a_man_beside_the_ram_is_still_routed_out() {
    let (mut r, _, man) = ram_and_man();
    place(&mut r, man, 20, 21);
    r.fighters[man].target = (20, 12);
    r.request_path_with(man, false);
    assert!(!r.fighters[man].path.is_empty(), "a start inside the marks has a route");
}
