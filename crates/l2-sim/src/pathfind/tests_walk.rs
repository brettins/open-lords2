use super::*;
use crate::siege::{SiegeState, FLAG_DRAWBRIDGE, FLAG_WALL, SURFACE_BAILEY};
use crate::terrain::Cell;

const CUP: [(u8, u8); 8] = [(11, 8), (12, 8), (13, 8), (13, 9), (13, 10), (13, 11), (12, 11), (11, 11)];

/// Eight comrades in a cup before the man. `Path_LineIsClear` (`0x004710F2`) reads their 998, both walkers
/// end in the cup, and `Path_Search` (`0x0047095E`) floods. Ablation: the flood fill skipped where
/// terrain alone leaves the line clear; no route comes back.
#[test]
fn a_man_before_a_cup_of_comrades_is_routed_round_it() {
    let mut g = Grid::open();
    for (x, y) in CUP {
        g.occupy(Pos::new(x, y));
    }
    let (start, dest) = (Pos::new(10, 10), Pos::new(30, 10));
    assert!(g.walk_line(start, dest).is_none(), "both walkers are caught");
    let s = search(&g, start, dest);
    assert_eq!(s.outcome, Outcome::Found);
    let path = extract(&g, &s, start, dest);
    assert_eq!(path.last(), Some(&dest));
    assert!(path.iter().all(|p| !g.occupied[p.index()]), "{path:?}");
}

/// `Path_LineIsClear` (`0x004710F2`, `00470000.c:507`) steps only where `g_pathStepCost` is 0.
/// Ablation: `&& self.step_cost[n] == 0` out of `walk_line`; the walk crosses the charged row.
#[test]
fn the_walk_does_not_enter_a_charged_cell() {
    let mut g = Grid::open();
    for x in 0..DIM as u8 {
        g.set_cost(Pos::new(x, 20), 4);
    }
    let (start, dest) = (Pos::new(30, 10), Pos::new(30, 30));
    assert!(g.walk_line(start, dest).is_none());
    assert_eq!(search(&g, start, dest).outcome, Outcome::Found, "the flood fill pays the charge");
}

fn at(cost: &[u8], x: usize, y: usize) -> u8 {
    cost[y * DIM + x]
}

/// `Path_BuildStepCost` (`0x00471DA6`, `00470000.c:848-877`). Ablation: any one row of `SOUTH`.
#[test]
fn a_wall_costs_a_hundred_and_charges_the_four_rows_south_of_it() {
    for flag in [FLAG_WALL, FLAG_DRAWBRIDGE] {
        let mut cells = vec![Cell::default(); CELLS];
        cells[20 * DIM + 30].flags = flag;
        let cost = Grid::build_step_cost(&cells, false);
        assert_eq!([20, 21, 22, 23, 24, 25].map(|y| at(&cost, 30, y)), [100, 12, 8, 4, 4, 0]);
        for y in [23, 24] {
            assert_eq!([28, 29, 31, 32].map(|x| at(&cost, x, y)), [0, 4, 4, 0]);
        }
        assert_eq!(cost.iter().filter(|&&c| c != 0).count(), 9);
    }
}

/// `Path_BuildStepCost` (`0x00471DA6`, `00470000.c:859-871`): surface 5 diagonal to a cell at elevation 1,
/// with `DAT_0057C910` up. Ablations: `if stone`; `.skip(1)`.
#[test]
fn a_stone_castle_charges_bailey_diagonal_to_a_step_up() {
    let mut cells = vec![Cell { surface: SURFACE_BAILEY, ..Cell::default() }; CELLS];
    cells[20 * DIM + 30].elevation = 1;
    assert!(Grid::build_step_cost(&cells, false).iter().all(|&c| c == 0));
    let cost = Grid::build_step_cost(&cells, true);
    let charged: Vec<usize> = (0..CELLS).filter(|&c| cost[c] == 4).collect();
    assert_eq!(charged, [19 * DIM + 29, 19 * DIM + 31, 21 * DIM + 29, 21 * DIM + 31]);
}

/// `DAT_0057C910`: `g_castleLevel >= 2` (`00470000.c:3258-3265`), or `DAT_004D4B58[row]`. Ablations: `>= 3`; the
/// skirmish arm.
#[test]
fn a_skirmish_castle_is_stone_by_its_row() {
    let stone = |level, skirmish| SiegeState { skirmish, ..SiegeState::castle(level) }.is_stone();
    assert_eq!([0, 1, 2, 3, 4].map(|l| stone(l, false)), [false, false, true, true, true]);
    assert_eq!([0, 1, 2, 3, 4].map(|l| stone(l, true)), [false, false, false, false, true]);
}
