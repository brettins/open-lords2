#![allow(unused_imports)]
use super::*;
use super::grid::*;
use super::search_part::*;


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_adjacent_target_needs_no_search_at_all() {
        let g = Grid::open();
        let s = search(&g, Pos::new(10, 10), Pos::new(11, 11));
        assert_eq!(s.outcome, Outcome::NoSearchNeeded);
        assert!(s.cost.is_empty(), "the cost field is never even allocated");
    }

    /// `Path_LineIsClear` (`0x004710F2`, `00470000.c:467-500`) seeds by sign. Ablation, run: `walk_line` seeded by `facing_from_delta`; (11, 11) stays unvisited.
    #[test]
    fn the_line_walk_leaves_a_shallow_target_on_the_diagonal() {
        let cost = Grid::open().walk_line(Pos::new(10, 10), Pos::new(20, 11)).expect("a clear line");
        assert_ne!(cost[11 * DIM + 11], 0);
    }

    #[test]
    fn a_clear_line_needs_no_search_either() {
        let g = Grid::open();
        let s = search(&g, Pos::new(5, 5), Pos::new(40, 40));
        assert_eq!(s.outcome, Outcome::NoSearchNeeded);
    }

    fn wall_with_gap(x: u8, gap_y: u8) -> Grid {
        let mut g = Grid::open();
        for y in 0..DIM as u8 {
            if y != gap_y {
                g.block(Pos::new(x, y));
            }
        }
        g
    }

    #[test]
    fn counters_above_the_cleared_region_survive_into_the_next_search() {
        assert_eq!(CLEARED_COUNTERS, 4096);
        assert!(CLEARED_COUNTERS < CELLS, "there would be nothing to carry over");

        let costly = |x: u8, gap_y: u8| {
            let mut g = wall_with_gap(x, gap_y);
            for i in 0..CELLS {
                g.step_cost[i] = 1;
            }
            g
        };

        let high_gap = Pos::new(20, 60);
        assert!(high_gap.index() >= CLEARED_COUNTERS);
        let long = costly(20, 60);
        let (lo_start, lo_dest) = (Pos::new(5, 10), Pos::new(35, 10));

        let top = costly(60, 5);
        let (hi_start, hi_dest) = (Pos::new(50, 2), Pos::new(70, 2));

        let mut scratch = Scratch::new();
        assert_eq!(search_with(&mut scratch, &long, lo_start, lo_dest).outcome, Outcome::Found);

        let marked_high = scratch.visits()[high_gap.index()];
        let marked_low = scratch.visits()[..CLEARED_COUNTERS].iter().filter(|&&v| v > 0).count();
        assert!(marked_high > 0, "the first search never counted the low gap");
        assert!(marked_low > 0, "the first search never touched the cleared region");

        assert_eq!(search_with(&mut scratch, &top, hi_start, hi_dest).outcome, Outcome::Found);

        assert_eq!(
            scratch.visits()[high_gap.index()],
            marked_high,
            "cell {} is above the cleared region and must keep its count",
            high_gap.index()
        );
        let cleared_and_untouched = (0..CLEARED_COUNTERS)
            .find(|&i| i / DIM > 20 && i / DIM < 45)
            .expect("a row between the two searches");
        assert_eq!(
            scratch.visits()[cleared_and_untouched],
            0,
            "cell {cleared_and_untouched} is inside the cleared region and must have been reset"
        );
    }

    #[test]
    fn a_fresh_scratch_gives_a_repeatable_search() {
        let g = wall_with_gap(20, 60);
        let (start, dest) = (Pos::new(5, 55), Pos::new(35, 55));
        let a = search_with(&mut Scratch::new(), &g, start, dest);
        let b = search_with(&mut Scratch::new(), &g, start, dest);
        assert_eq!(a.outcome, b.outcome);
        assert_eq!(a.cost, b.cost);
        assert_eq!(search(&g, start, dest).cost, a.cost, "the convenience wrapper agrees");
    }

    fn wall_at(x: u8) -> Grid {
        let mut g = Grid::open();
        for y in 0..DIM as u8 {
            if y != 40 {
                g.block(Pos::new(x, y));
            }
        }
        g
    }

    #[test]
    fn a_blocked_line_forces_a_search_that_finds_the_gap() {
        let g = wall_at(20);
        let (start, dest) = (Pos::new(5, 10), Pos::new(35, 10));
        assert!(!g.line_is_clear(start, dest));

        let s = search(&g, start, dest);
        assert_eq!(s.outcome, Outcome::Found);

        let path = extract(&g, &s, start, dest);
        assert!(!path.is_empty());
        assert_eq!(*path.last().unwrap(), dest);
        let mut prev = start;
        for p in &path {
            assert!(chebyshev(prev, *p) == 1, "{prev:?} -> {p:?} is not a step");
            assert!(!g.blocked[p.y as usize * DIM + p.x as usize]);
            prev = *p;
        }
        assert!(path.iter().any(|p| p.x == 20 && p.y == 40));
    }

    #[test]
    fn a_fully_walled_destination_is_unreachable() {
        let mut g = Grid::open();
        let dest = Pos::new(40, 40);
        for (dx, dy) in NEIGHBOURS {
            g.block(Pos::new((40 + dx) as u8, (40 + dy) as u8));
        }
        let s = search(&g, Pos::new(5, 5), dest);
        assert_eq!(s.outcome, Outcome::Unreachable);
        assert!(extract(&g, &s, Pos::new(5, 5), dest).is_empty());
    }

    #[test]
    fn expensive_ground_is_still_walked_when_it_is_the_only_way_through() {
        let mut g = wall_at(20);
        g.set_cost(Pos::new(20, 40), 8);

        let (start, dest) = (Pos::new(5, 10), Pos::new(35, 10));
        let s = search(&g, start, dest);
        assert_eq!(s.outcome, Outcome::Found);
        let path = extract(&g, &s, start, dest);
        assert!(path.iter().any(|p| p.x == 20 && p.y == 40));
    }

    #[test]
    fn the_step_cost_surcharge_lands_in_the_recorded_cost() {
        let (start, dest) = (Pos::new(5, 10), Pos::new(35, 10));
        let gap = Pos::new(20, 40);

        let free = search(&wall_at(20), start, dest);
        let mut g = wall_at(20);
        g.set_cost(gap, 8);
        let dear = search(&g, start, dest);

        assert_eq!(free.outcome, Outcome::Found);
        assert_eq!(dear.outcome, Outcome::Found);
        assert_eq!(
            dear.cost[gap.index()] - free.cost[gap.index()],
            8,
            "the gap itself should carry its own surcharge"
        );
        assert_eq!(
            dear.cost[dest.index()] - free.cost[dest.index()],
            8,
            "and everything downstream should inherit it exactly once"
        );
    }

    #[test]
    fn a_cost_is_never_relaxed_by_a_cheaper_later_route() {
        let mut g = Grid::open();
        for y in 0..DIM as u8 {
            if y != 40 {
                g.block(Pos::new(20, y));
            }
        }
        g.set_cost(Pos::new(20, 40), 50);
        let (start, dest) = (Pos::new(5, 10), Pos::new(35, 10));
        let s = search(&g, start, dest);
        assert_eq!(s.outcome, Outcome::Found);
        assert!(
            s.cost[dest.index()] > 50,
            "the surcharge was relaxed away: {}",
            s.cost[dest.index()]
        );
    }

    /// `Path_BuildBlockedMap` (`0x00471F45`) writes 998 over the cells it marks, terrain's 999 included.
    /// Ablation: swap `occupied` and `blocked` back in `search_with`.
    #[test]
    fn an_engines_neighbours_are_occupied_and_an_occupied_destination_beside_terrain_is_reachable() {
        let mut g = Grid::open();
        g.occupy_around_engine(Pos::new(20, 20));
        assert!(g.occupied[19 * DIM + 19] && g.occupied[21 * DIM + 21] && g.occupied[20 * DIM + 19]);
        assert!(!g.occupied[20 * DIM + 20], "its own cell is its owner's business");
        g.block(Pos::new(21, 20));
        let s = search(&g, Pos::new(5, 20), Pos::new(21, 20));
        assert_eq!(s.outcome, Outcome::Found, "the 998 over the 999 is cleared at the destination");
    }

    #[test]
    fn an_occupied_destination_is_reachable_but_blocked_terrain_is_not() {
        let (start, dest) = (Pos::new(5, 10), Pos::new(35, 10));

        let mut occupied = wall_at(20);
        occupied.occupy(dest);
        let s = search(&occupied, start, dest);
        assert_eq!(
            s.outcome,
            Outcome::Found,
            "a friendly figure on the target cell must not make it unreachable"
        );
        assert!(!extract(&occupied, &s, start, dest).is_empty());

        let mut walled = wall_at(20);
        walled.block(dest);
        assert_eq!(search(&walled, start, dest).outcome, Outcome::Unreachable);
    }

    #[test]
    fn a_friendly_figure_is_routed_around_not_through() {
        let mut g = wall_at(20);
        g.occupy(Pos::new(20, 40));
        let (start, dest) = (Pos::new(5, 10), Pos::new(35, 10));
        assert_eq!(
            search(&g, start, dest).outcome,
            Outcome::Unreachable,
            "a figure standing in the only gap seals it"
        );
    }

    #[test]
    fn a_cliff_cannot_be_climbed_but_level_five_can() {
        let mut g = Grid::open();
        for y in 0..DIM as u8 {
            if y != 40 {
                g.set_elevation(Pos::new(20, y), 4); // two levels up from 0
            }
        }
        let (start, dest) = (Pos::new(5, 10), Pos::new(35, 10));
        assert!(!g.line_is_clear(start, dest), "a cliff blocks line of sight");

        let s = search(&g, start, dest);
        assert_eq!(s.outcome, Outcome::Found);
        let path = extract(&g, &s, start, dest);
        assert!(path.iter().any(|p| p.y == 40), "must use the level gap");
    }

    #[test]
    fn the_same_grid_always_yields_the_same_path() {
        let g = wall_at(30);
        let (start, dest) = (Pos::new(2, 2), Pos::new(60, 70));
        let first = extract(&g, &search(&g, start, dest), start, dest);
        for _ in 0..8 {
            let again = extract(&g, &search(&g, start, dest), start, dest);
            assert_eq!(first, again, "pathfinding must be reproducible");
        }
        assert!(!first.is_empty());
    }

    #[test]
    fn a_path_never_exceeds_the_waypoint_limit() {
        let g = wall_at(40);
        let (start, dest) = (Pos::new(0, 0), Pos::new(79, 79));
        let path = extract(&g, &search(&g, start, dest), start, dest);
        assert!(path.len() <= MAX_WAYPOINTS, "got {}", path.len());
    }

    /// `Path_NearestReachedNear` (`0x0047265D`). A destination walled in: the answer is a cell
    /// the flood reached beside the wall; none from the figure's own cell (`00470000.c:1193`),
    /// and none at another elevation (`:1188`). Ablations: `if grid.elevation[c] != level`, and
    /// the `return None` on the own cell.
    #[test]
    fn a_walled_in_destination_answers_the_nearest_cell_the_flood_reached() {
        let mut g = Grid::open();
        for d in -2i32..=2 {
            for (x, y) in [(40 + d, 28), (40 + d, 32), (38, 30 + d), (42, 30 + d)] {
                g.block(Pos::new(x as u8, y as u8));
            }
        }
        let (start, dest) = (Pos::new(40, 60), Pos::new(40, 30));
        let s = search(&g, start, dest);
        assert_eq!(s.outcome, Outcome::Unreachable);
        let near = nearest_reached_near(&g, &s, start, dest).expect("a reached cell");
        assert_eq!(chebyshev(near, dest), 3, "{near:?}: the first square with a reached cell");
        assert!(s.cost[near.y as usize * DIM + near.x as usize] != 0);

        let beside = Pos::new(40, 33);
        let s = search(&g, beside, dest);
        assert_eq!(nearest_reached_near(&g, &s, beside, dest), None, "his own cell is in the square");

        g.set_elevation(dest, 1);
        let s = search(&g, start, dest);
        assert_eq!(nearest_reached_near(&g, &s, start, dest), None, "no reached cell on the destination's level");
    }
}
