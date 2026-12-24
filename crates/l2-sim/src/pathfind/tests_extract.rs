use super::*;

fn field(cells: &[((u8, u8), u16)]) -> Search {
    let mut cost = vec![0u16; CELLS];
    for &((x, y), c) in cells {
        cost[Pos::new(x, y).index()] = c;
    }
    Search { outcome: Outcome::Found, cost }
}

/// `Path_Extract` (`0x00472392`, `00470000.c:1068-1083`) [V]. Ablation, run: drop `|| (c == best_cost && …)` in
/// `extract`; the route bends through (11, 11).
#[test]
fn a_tie_takes_the_straight_line_toward_the_start() {
    let s = field(&[((10, 10), 1), ((11, 9), 2), ((11, 10), 2), ((11, 11), 2), ((12, 10), 3)]);
    let path = extract(&Grid::open(), &s, Pos::new(10, 10), Pos::new(12, 10));
    assert_eq!(path, vec![Pos::new(11, 10), Pos::new(12, 10)]);
}

/// `00470000.c:1069` [V]: `g_cellIndexNeighbours` runs in facing order, north first. Ablation, run: iterate `NEIGHBOURS`; the route goes through (11, 9).
#[test]
fn a_tie_off_the_straight_line_takes_the_first_neighbour_in_facing_order() {
    let s = field(&[((10, 10), 1), ((11, 9), 2), ((11, 11), 2), ((12, 10), 3)]);
    let path = extract(&Grid::open(), &s, Pos::new(10, 10), Pos::new(12, 10));
    assert_eq!(path, vec![Pos::new(11, 11), Pos::new(12, 10)]);
}
