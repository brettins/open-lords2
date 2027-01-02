//! C473: [`nearest_reached_near`] reads each square's rim; the original, `Path_NearestReachedNear` (`0x0047265D`), the whole square.

use super::*;

fn whole_squares(grid: &Grid, s: &Search, start: Pos, dest: Pos) -> Option<Pos> {
    let level = grid.elevation[dest.index()];
    for r in 0..30i32 {
        let span = |v: u8| (v as i32 - r).max(0)..(v as i32 + r + 1).min(DIM as i32);
        let mut best: Option<(u16, usize)> = None;
        for (y, x) in span(dest.y).flat_map(|y| span(dest.x).map(move |x| (y, x))) {
            let c = y as usize * DIM + x as usize;
            if grid.elevation[c] != level {
                continue;
            }
            if s.cost[c] != 0 && s.cost[c] < best.map_or(900, |b| b.0) {
                best = Some((s.cost[c], c));
            }
            if c == start.index() {
                return None;
            }
        }
        if let Some((_, c)) = best.filter(|b| b.1 != 0) {
            return Some(Pos::new((c % DIM) as u8, (c / DIM) as u8));
        }
    }
    None
}

/// Ablations, run: `best` made new for each square (cell 0's cost is forgotten); the rim's sides without the right one.
#[test]
fn the_rims_answer_as_the_whole_squares_do() {
    let mut rng = l2_net::Pcg32::new(466, 1);
    let (mut found, mut none, mut past_cell_0) = (0, 0, 0);
    for case in 0..6000 {
        let mut r = |n: u32| rng.next_u32() % n;
        let mut grid = Grid::open();
        let mut s = Search { outcome: Outcome::Unreachable, cost: vec![0; CELLS] };
        // Half the cases crowd the corner that holds cell 0.
        let side = if case % 2 == 0 { 9 } else { DIM as u32 };
        for _ in 0..r(40) {
            s.cost[Pos::new(r(side) as u8, r(side) as u8).index()] = [1, 5, 6, 7, 899, 900, 999][r(7) as usize];
        }
        if case % 4 == 0 {
            s.cost[0] = 1 + r(9) as u16;
        }
        for _ in 0..r(200) {
            grid.elevation[Pos::new(r(side) as u8, r(side) as u8).index()] = 1;
        }
        let (start, dest) = (Pos::new(r(DIM as u32) as u8, r(DIM as u32) as u8), Pos::new(r(side) as u8, r(side) as u8));
        let want = whole_squares(&grid, &s, start, dest);
        assert_eq!(nearest_reached_near(&grid, &s, start, dest), want, "case {case}: {start:?} to {dest:?}");
        if want.is_some() { found += 1 } else { none += 1 }
        let reach = |p: Pos| chebyshev(p, dest);
        past_cell_0 += (s.cost[0] != 0 && want.is_some_and(|w| reach(w) > reach(Pos::new(0, 0)))) as u32;
    }
    assert!(found > 500 && none > 500 && past_cell_0 > 20, "{found} {none} {past_cell_0}");
}
