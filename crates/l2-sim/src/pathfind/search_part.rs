use super::*;


pub fn search(grid: &Grid, start: Pos, dest: Pos) -> Search {
    search_with(&mut Scratch::new(), grid, start, dest)
}

pub fn search_with(scratch: &mut Scratch, grid: &Grid, start: Pos, dest: Pos) -> Search {
    if chebyshev(start, dest) < 2 {
        return Search { outcome: Outcome::NoSearchNeeded, cost: Vec::new() };
    }
    // Path_Search 0x0047095E 00470000.c:281-283: the flood fill runs only when the walk fails, and
    // Path_Extract reads the walk's field when it does not [V]
    if let Some(cost) = grid.walk_line(start, dest) {
        return Search { outcome: Outcome::Found, cost };
    }

    // Path_Search 0x0047095E 00470000.c:284-292: the 999 template, 998 written over it, a 998 destination cleared [V]
    let mut cost = grid.cost_template();
    scratch.begin();
    let visits = &mut scratch.visits;

    let (si, di) = (start.index(), dest.index());
    if cost[di] == OCCUPIED {
        cost[di] = 0;
    } else if cost[di] > OCCUPIED {
        return Search { outcome: Outcome::Unreachable, cost };
    }
    cost[si] = 1;

    // C473: a fixed length drops the bounds check at each cell.
    let elevation: &[u8; CELLS] = grid.elevation[..].try_into().unwrap();
    let step_cost: &[u8; CELLS] = grid.step_cost[..].try_into().unwrap();
    let after = |i: usize| if i + 1 == QUEUE_CAP { 0 } else { i + 1 };
    let mut queue = vec![0u16; QUEUE_CAP];
    queue[0] = si as u16;
    let (mut head, mut tail) = (0usize, 1usize);

    while head != tail {
        let cur = queue[head] as usize;
        head = after(head);

        if cost[di] != 0 {
            break;
        }

        if step_cost[cur] != 0 {
            let seen = visits[cur];
            visits[cur] = visits[cur].saturating_add(1);
            if seen < step_cost[cur] {
                queue[tail] = cur as u16;
                tail = after(tail);
                continue;
            }
        }

        let (here, level) = (cost[cur], elevation[cur]);
        let mut reach = |n: usize| {
            if cost[n] != 0 || !levels_allow(level, elevation[n]) {
                return;
            }
            cost[n] = here.saturating_add(1).saturating_add(step_cost[n] as u16);
            queue[tail] = n as u16;
            tail = after(tail);
        };
        let (cx, cy) = (cur % DIM, cur / DIM);
        if (1..DIM - 1).contains(&cx) && (1..DIM - 1).contains(&cy) {
            // Path_Search 0x0047095E 00470000.c:307-394: clockwise from north, as FACING_DELTA [V]
            STEPS.iter().for_each(|&s| reach(cur.wrapping_add_signed(s)));
        } else {
            for (dx, dy) in FACING_DELTA {
                let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
                if (0..DIM as i32).contains(&nx) && (0..DIM as i32).contains(&ny) {
                    reach(ny as usize * DIM + nx as usize);
                }
            }
        }
    }

    let outcome = if cost[di] != 0 && cost[di] < OCCUPIED {
        Outcome::Found
    } else {
        Outcome::Unreachable
    };
    Search { outcome, cost }
}

/// `Path_Extract` (`0x00472392`, `00470000.c:1068-1083`) [V]: neighbours in facing order, the
/// running best starts at the cell's own cost, a tie takes the neighbour on `Dir_FromDelta` toward the start.
pub fn extract(grid: &Grid, s: &Search, start: Pos, dest: Pos) -> Vec<Pos> {
    if s.outcome != Outcome::Found {
        return Vec::new();
    }
    let mut path = Vec::new();
    let mut cur = dest.index();
    let si = start.index();

    while cur != si {
        // [V] 0x96 waypoints answer 150, no route, reached or not (`00470000.c:1126-1127`, `00480000.c:6558`)
        if path.len() >= MAX_WAYPOINTS {
            return Vec::new();
        }
        path.push(Pos::new((cur % DIM) as u8, (cur / DIM) as u8));
        let (cx, cy) = ((cur % DIM) as i32, (cur / DIM) as i32);
        let toward = crate::facing::dir_from_delta(start.x as i32 - cx, start.y as i32 - cy);
        let mut best: Option<usize> = None;
        let mut best_cost = cost_of(s, cur);
        for (dir, (dx, dy)) in crate::facing::FACING_DELTA.into_iter().enumerate() {
            let (nx, ny) = (cx + dx, cy + dy);
            if nx < 0 || ny < 0 || nx >= DIM as i32 || ny >= DIM as i32 {
                continue;
            }
            let n = ny as usize * DIM + nx as usize;
            let c = cost_of(s, n);
            // [V] one level either way, with no exception for elevation 5 (`00470000.c:1074`)
            if c == 0 || c >= OCCUPIED || !grid.step_allowed(cur, n) {
                continue;
            }
            if c < best_cost || (c == best_cost && Some(dir as u8) == toward) {
                best = Some(n);
                best_cost = c;
            }
        }
        match best {
            Some(n) => cur = n,
            None => return Vec::new(),
        }
    }
    if path.len() >= MAX_WAYPOINTS {
        return Vec::new();
    }
    path.reverse();
    path
}

/// `Path_NearestReachedNear` (`0x0047265D`): after `Path_Extract` fails, the squares of radius
/// 0 to 29 round the destination, which the original scans whole, row by row, for the cheapest cell the
/// flood reached (`cost != 0 && cost < 900`) at the destination's elevation. The first square
/// holding one answers. A square that comes to the figure's own cell at that elevation answers
/// nothing (`00470000.c:1193-1195`).
pub fn nearest_reached_near(grid: &Grid, s: &Search, start: Pos, dest: Pos) -> Option<Pos> {
    let level = grid.elevation[dest.index()];
    // C473 `[D]`, the same answers: after radius 0 only the rim is read, since the inside answered nothing.
    // `best` carries over: only cell 0 can be left in it, and a whole scan reads cell 0 first.
    let mut best: Option<(u16, usize)> = None;
    for radius in 0..30i32 {
        let x0 = (dest.x as i32 - radius).max(0);
        let y0 = (dest.y as i32 - radius).max(0);
        let x1 = (dest.x as i32 + radius + 1).min(DIM as i32);
        let y1 = (dest.y as i32 + radius + 1).min(DIM as i32);
        for y in y0..y1 {
            let whole = (y - dest.y as i32).abs() == radius;
            let step = if whole { 1 } else { 2 * radius as usize };
            let from = if whole { x0 } else { dest.x as i32 - radius };
            for x in (from..x1).step_by(step).filter(|&x| x >= 0) {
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

