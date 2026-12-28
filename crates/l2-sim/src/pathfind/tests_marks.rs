use super::*;

/// `Path_BuildBlockedMap` (`0x00471F45`) writes 998 over the cells it marks, terrain's 999 included.
/// Ablation: swap `occupied` and `blocked` back in `Grid::cost_template`.
#[test]
fn an_engines_neighbours_are_occupied_and_an_occupied_destination_beside_terrain_is_reachable() {
    let mut g = Grid::open();
    g.occupy_around_engine(Pos::new(20, 20));
    assert!(g.occupied[19 * DIM + 19] && g.occupied[21 * DIM + 21] && g.occupied[20 * DIM + 19]);
    assert!(!g.occupied[20 * DIM + 20], "its own cell is left to the same-owner rule");
    g.block(Pos::new(21, 20));
    let s = search(&g, Pos::new(5, 20), Pos::new(21, 20));
    assert_eq!(s.outcome, Outcome::Found, "the 998 over the 999 is cleared at the destination");
}

/// `Path_SearchSiege` (`0x00471718`) starts from an empty map and marks figures only. Ablations: `may_step` to
/// `step_allowed` (the cliff stops both walkers), and the `OCCUPIED` return (a taken cell is walked at).
#[test]
fn a_moat_digger_is_walked_over_ditch_and_cliff_but_round_a_figure() {
    let mut g = Grid::open();
    for y in 0..DIM as u8 {
        g.block(Pos::new(15, y));
        g.set_elevation(Pos::new(15, y), 4);
    }
    g.occupy(Pos::new(10, 20));
    let (from, to) = (Pos::new(5, 20), Pos::new(20, 20));
    let s = g.walk_siege(from, to);
    assert_eq!(s.outcome, Outcome::Found);
    assert_eq!(s.cost[10 + 20 * DIM], OCCUPIED, "he goes round the man in his way");
    g.occupy(to);
    assert_eq!(g.walk_siege(from, to).outcome, Outcome::Unreachable);
}
