use super::*;
use l2_sim::runner::{BattleRunner, Conclusion};
use l2_sim::{Side, SIDE_A, SIDE_B};

/// [D] C445, ours: the original waits as long as a battle takes ([`MAX_TICKS`]).
pub const FIGHT_OUT_TICKS: u32 = 40_000;

/// [D] C445, ours: ticks without a wound before both armies in a field are told to close, by `g_aiCommitCounter`'s own
/// count for an army short of bows (`UnitOrder_FieldFoot`, `0x0048ACD2`); after two such spells every unit goes at the nearest.
const QUIET: u32 = 1_000;
const COMMIT: i32 = 20;

/// [D] C445, B381, ours: the battle from where it stands, until it ends. `None` after [`FIGHT_OUT_TICKS`].
pub fn fight_out(runner: &mut BattleRunner) -> Option<Conclusion> {
    if runner.siege.is_siege {
        siege_out(runner)
    } else {
        field_out(runner)
    }
}

/// A computer lord's men fight on as they were. A player's besiegers take `Battle_UpdateAllUnits`'s siege orders
/// (`0x00489401`), which know the engines; a player's garrison goes at the nearest enemy once the gate is down.
fn siege_out(runner: &mut BattleRunner) -> Option<Conclusion> {
    let garrison = is_players(runner, SIDE_A);
    runner.set_commander(SIDE_A, garrison);
    runner.set_commander(SIDE_B, false);
    for tick in 0..FIGHT_OUT_TICKS {
        if let Some(c) = runner.conclusion() {
            return Some(c);
        }
        if tick % RECHARGE_EVERY == 0 && runner.siege.gate_breached && garrison {
            point_at_nearest(runner, SIDE_A);
        }
        runner.step();
    }
    runner.conclusion()
}

/// Both armies take the computer's field orders (`g_unitOrderTableField`), so neither side has the better general.
fn field_out(runner: &mut BattleRunner) -> Option<Conclusion> {
    runner.lead_both(if is_players(runner, SIDE_A) { SIDE_B } else { SIDE_A });
    let (mut wounds, mut since) = (wounds_of(runner), 0);
    for tick in 0..FIGHT_OUT_TICKS {
        if let Some(c) = runner.conclusion() {
            return Some(c);
        }
        if tick % RECHARGE_EVERY == 0 {
            let now = wounds_of(runner);
            if now != wounds {
                (wounds, since) = (now, tick);
            }
            let quiet = tick - since;
            if quiet > 0 && quiet % QUIET == 0 {
                runner.commit_both(COMMIT);
            }
            let close = quiet >= 2 * QUIET;
            for side in [SIDE_B, SIDE_A] {
                if is_players(runner, side) != close {
                    runner.set_commander(side, close);
                }
                if close {
                    point_at_nearest(runner, side);
                }
            }
        }
        runner.step();
    }
    runner.conclusion()
}

fn wounds_of(runner: &BattleRunner) -> (u32, u32) {
    let alive = runner.sim.figures.iter().filter(|f| f.is_alive());
    alive.fold((0, 0), |(men, hits), f| (men + f.men as u32, hits + f.hits as u32))
}

fn is_players(runner: &BattleRunner, side: Side) -> bool {
    runner.units.live().any(|u| runner.units.get(u).side == side && runner.units.get(u).human)
}
