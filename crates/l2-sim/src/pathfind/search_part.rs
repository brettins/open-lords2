#![allow(unused_imports)]
use super::*;
use super::grid::*;
use super::tests_part::*;


pub fn search(grid: &Grid, start: Pos, dest: Pos) -> Search {
    search_with(&mut Scratch::new(), grid, start, dest)
}

pub fn search_with(scratch: &mut Scratch, grid: &Grid, start: Pos, dest: Pos) -> Search {
    if chebyshev(start, dest) < 2 || grid.line_is_clear(start, dest) {
        return Search { outcome: Outcome::NoSearchNeeded, cost: Vec::new() };
    }

    let mut cost = vec![0u16; CELLS];
    for (i, c) in cost.iter_mut().enumerate() {
        if grid.blocked[i] {
            *c = IMPASSABLE;
        } else if grid.occupied[i] {
            *c = OCCUPIED;
        }
    }
    scratch.begin();
    let visits = &mut scratch.visits;

    let (si, di) = (start.index(), dest.index());
    if cost[di] == OCCUPIED {
        cost[di] = 0;
    } else if cost[di] > OCCUPIED {
        return Search { outcome: Outcome::Unreachable, cost };
    }
    cost[si] = 1;

    let mut queue = vec![0u16; QUEUE_CAP];
    let (mut head, mut tail) = (0usize, 0usize);
    queue[tail] = si as u16;
    tail = (tail + 1) % QUEUE_CAP;

    while head != tail {
        let cur = queue[head] as usize;
        head = (head + 1) % QUEUE_CAP;

        if cost[di] != 0 {
            break;
        }

        if grid.step_cost[cur] != 0 {
            let seen = visits[cur];
            visits[cur] = visits[cur].saturating_add(1);
            if seen < grid.step_cost[cur] {
                queue[tail] = cur as u16;
                tail = (tail + 1) % QUEUE_CAP;
                continue;
            }
        }

        for (dx, dy) in NEIGHBOURS {
            let nx = (cur % DIM) as i32 + dx;
            let ny = (cur / DIM) as i32 + dy;
            if nx < 0 || ny < 0 || nx >= DIM as i32 || ny >= DIM as i32 {
                continue;
            }
            let n = ny as usize * DIM + nx as usize;
            if cost[n] != 0 || !grid.step_allowed(cur, n) {
                continue;
            }
            cost[n] = cost[cur]
                .saturating_add(1)
                .saturating_add(grid.step_cost[n] as u16);
            queue[tail] = n as u16;
            tail = (tail + 1) % QUEUE_CAP;
        }
    }

    let outcome = if cost[di] != 0 && cost[di] < OCCUPIED {
        Outcome::Found
    } else {
        Outcome::Unreachable
    };
    Search { outcome, cost }
}

pub fn extract(grid: &Grid, s: &Search, start: Pos, dest: Pos) -> Vec<Pos> {
    if s.outcome != Outcome::Found {
        return Vec::new();
    }
    let mut path = Vec::new();
    let mut cur = dest.index();
    let si = start.index();

    while cur != si && path.len() < MAX_WAYPOINTS {
        path.push(Pos::new((cur % DIM) as u8, (cur / DIM) as u8));
        let mut best: Option<usize> = None;
        for (dx, dy) in NEIGHBOURS {
            let nx = (cur % DIM) as i32 + dx;
            let ny = (cur / DIM) as i32 + dy;
            if nx < 0 || ny < 0 || nx >= DIM as i32 || ny >= DIM as i32 {
                continue;
            }
            let n = ny as usize * DIM + nx as usize;
            if cost_of(s, n) == 0 || cost_of(s, n) >= OCCUPIED || !grid.step_allowed(cur, n) {
                continue;
            }
            if best.is_none() || cost_of(s, n) < cost_of(s, best.unwrap()) {
                best = Some(n);
            }
        }
        match best {
            Some(n) if cost_of(s, n) < cost_of(s, cur) => cur = n,
            _ => return Vec::new(),
        }
    }
    path.reverse();
    path
}

/// `Path_NearestReachedNear` (`0x0047265D`): after `Path_Extract` fails, the squares of radius
/// 0 to 29 round the destination, each scanned whole and row by row, for the cheapest cell the
/// flood reached (`cost != 0 && cost < 900`) at the destination's elevation. The first square
/// holding one answers. A square that comes to the figure's own cell at that elevation answers
/// nothing (`00470000.c:1193-1195`).
pub fn nearest_reached_near(grid: &Grid, s: &Search, start: Pos, dest: Pos) -> Option<Pos> {
    let level = grid.elevation[dest.index()];
    for radius in 0..30i32 {
        let x0 = (dest.x as i32 - radius).max(0);
        let y0 = (dest.y as i32 - radius).max(0);
        let x1 = (dest.x as i32 + radius + 1).min(DIM as i32);
        let y1 = (dest.y as i32 + radius + 1).min(DIM as i32);
        let mut best: Option<(u16, usize)> = None;
        for y in y0..y1 {
            for x in x0..x1 {
                let c = y as usize * DIM + x as usize;
                if grid.elevation[c] != level {
                    continue;
                }
                let cost = s.cost[c];
                if cost != 0 && cost < best.map_or(900, |b| b.0) {
                    best = Some((cost, c));
                }
                if (x as u8, y as u8) == (start.x, start.y) {
                    return None;
                }
            }
        }
        // `if (local_24 != 0)`: cell 0 is never an answer
        if let Some((_, c)) = best.filter(|b| b.1 != 0) {
            return Some(Pos::new((c % DIM) as u8, (c / DIM) as u8));
        }
    }
    None
}

fn cost_of(s: &Search, i: usize) -> u16 {
    s.cost[i]
}

