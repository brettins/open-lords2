//! The swap loop of #206: a player's army under seeded orders, and a count of men walking the
//! same two cells back and forth. `BattleMen_SwapPlaces` (`0x0049005F`) walks nobody.

use crate::runner::*;
use crate::Troop;

struct Lcg(u64);

impl Lcg {
    fn below(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as u32) % n
    }
}

const KINDS: [Troop; 6] =
    [Troop::Swordsmen, Troop::Pikemen, Troop::Macemen, Troop::Archers, Troop::Peasants, Troop::Knights];

/// Two to five player units against one peasant; every 150 ticks each unit is left alone, turned
/// to line or column, or sent to a random cell. Returns the longest run of crossings by one man
/// that each undo the one before. A crossing is a step that left him mid-cell, so the exchange
/// of a swap is not one.
pub(crate) fn longest_back_and_forth(seed: u64, ticks: u32) -> usize {
    let mut g = Lcg(seed);
    let mut mine: Vec<(Troop, u16)> = Vec::new();
    for _ in 0..(2 + g.below(4)) {
        mine.push((KINDS[g.below(6) as usize], 4 + g.below(9) as u16));
    }
    let mut r = BattleRunner::deploy_armies(
        blank_field(),
        seed,
        Army { troops: &[(Troop::Peasants, 1)], owner: 1, human: false },
        Army { troops: &mine, owner: 2, human: true },
    );
    // Per man: the crossing he last made, and how many in a row have each undone the one before.
    let mut last: Vec<((usize, usize), usize)> = vec![((0, 0), 0); r.fighters.len()];
    let mut longest = 0;
    for t in 0..ticks {
        if t % 150 == 0 {
            let units: Vec<usize> =
                r.units.live().filter(|&u| r.units.get(u).side == SIDE_A).collect();
            for u in units {
                match g.below(4) {
                    0 => {}
                    1 => {
                        let f = [Formation::Line, Formation::Column][g.below(2) as usize];
                        r.order_formation(u, f);
                    }
                    _ => {
                        let (x, y) = (8 + g.below(64) as u8, 8 + g.below(64) as u8);
                        r.order_full(u, x, y, None, false, Formation::Keep);
                    }
                }
            }
        }
        let before: Vec<usize> =
            r.fighters.iter().map(|f| f.y as usize * DIM + f.x as usize).collect();
        r.step();
        for (i, &from) in before.iter().enumerate() {
            let f = &r.fighters[i];
            let to = f.y as usize * DIM + f.x as usize;
            if to == from || f.progress.free || !r.is_alive(i) {
                continue;
            }
            let run = if last[i].0 == (to, from) { last[i].1 + 1 } else { 1 };
            last[i] = ((from, to), run);
            longest = longest.max(run);
        }
    }
    longest
}

/// Seed 165, twelve knights in file with their slots reversed: before #206 knights 8 and 10
/// walked (44, 20) and (45, 20) 34 times between ticks 75 and 474.
///
/// Ablation: put `begin_crossing` back in [`BattleRunner::swap_places`] and the run is over 30.
#[test]
fn men_of_one_unit_do_not_walk_two_cells_back_and_forth() {
    assert!(longest_back_and_forth(165, 700) < 4);
}

/// `L2_SWAP_SEEDS=200 cargo test -p l2-sim --lib swap_loop_scan -- --ignored --nocapture`
#[test]
#[ignore]
fn swap_loop_scan() {
    let seeds: u64 = std::env::var("L2_SWAP_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(200);
    let mut hits = 0;
    for seed in 1..=seeds {
        let run = longest_back_and_forth(seed, 3_000);
        if run >= 6 {
            hits += 1;
            println!("seed {seed}: one man crossed the same two cells {run} times running");
        }
    }
    println!("{hits} of {seeds} seeds");
}
