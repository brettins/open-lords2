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

/// `00470000.c:1069` [V]: `g_cellIndexNeighbours` runs in facing order, north first. Ablation, run: iterate `FACING_DELTA` in reverse; the route goes through (11, 9).
#[test]
fn a_tie_off_the_straight_line_takes_the_first_neighbour_in_facing_order() {
    let s = field(&[((10, 10), 1), ((11, 9), 2), ((11, 11), 2), ((12, 10), 3)]);
    let path = extract(&Grid::open(), &s, Pos::new(10, 10), Pos::new(12, 10));
    assert_eq!(path, vec![Pos::new(11, 11), Pos::new(12, 10)]);
}

/// `00470000.c:1126-1127` [V]: a 150th waypoint answers 150, no route. Ablation: both `path.len() >= MAX_WAYPOINTS` tests in `extract`.
#[test]
fn a_route_of_150_waypoints_is_no_route() {
    for (steps, want) in [(149usize, 149), (150, 0)] {
        // rows 0, 2, 4 joined corner to corner at alternate ends, so there is one way through
        let mut snake = Vec::new();
        for (row, y) in [0u8, 2, 4].into_iter().enumerate() {
            let xs: Vec<u8> = if row % 2 == 0 { (1..78).collect() } else { (1..78).rev().collect() };
            snake.extend(xs.iter().map(|&x| (x, y)));
            snake.push((if row % 2 == 0 { 78 } else { 0 }, y + 1));
        }
        let cells: Vec<_> = snake[..=steps].iter().enumerate().map(|(n, &c)| (c, n as u16 + 1)).collect();
        let at = |n: usize| Pos::new(snake[n].0, snake[n].1);
        assert_eq!(extract(&Grid::open(), &field(&cells), at(0), at(steps)).len(), want);
    }
}

/// `00470000.c:307-394` [V]: `Path_Search` tries a square's neighbours clockwise from north, so south-east is
/// fourth, and the search ends before the west square is spread from. Ablation: the order before #715,
/// N NW NE W E SW SE S, in `search_with`; (8, 10) is priced.
#[test]
fn the_search_spreads_clockwise_from_north() {
    let mut g = Grid::open();
    let dest = Pos::new(12, 12);
    g.set_cost(dest, 1); // turns the straight walk down, so the search runs
    let s = search(&g, Pos::new(10, 10), dest);
    let cost = |x: usize, y: usize| s.cost[y * DIM + x];
    assert_eq!((cost(12, 12), cost(10, 8), cost(8, 10)), (4, 3, 0));
}
