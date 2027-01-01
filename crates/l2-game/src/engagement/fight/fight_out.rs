use super::*;
use l2_sim::runner::{BattleRunner, Conclusion};
use l2_sim::{Side, SIDE_A, SIDE_B};

/// [D] C445, ours: the original waits as long as a battle takes ([`MAX_TICKS`]).
pub const FIGHT_OUT_TICKS: u32 = 40_000;

/// [D] C445, B381, ours: the battle from where it stands, until it ends. A computer lord's men fight on as they were.
/// A player's besiegers take `Battle_UpdateAllUnits`'s siege orders (`0x00489401`), which know the engines; any other
/// men of a player's go at the nearest enemy, a garrison's once the gate is down. `None` after [`FIGHT_OUT_TICKS`].
///
/// Not the computer for both sides: `Battle_UpdateStrengthAdvantage` (`0x0047FC01`) weighs its men against a
/// human's, so with none both armies hold back and a field battle can stand still for good.
pub fn fight_out(runner: &mut BattleRunner) -> Option<Conclusion> {
    let siege = runner.siege.is_siege;
    if siege {
        runner.set_commander(SIDE_B, false);
    }
    for tick in 0..FIGHT_OUT_TICKS {
        if let Some(c) = runner.conclusion() {
            return Some(c);
        }
        if tick % RECHARGE_EVERY == 0 && (!siege || runner.siege.gate_breached) {
            for side in [SIDE_B, SIDE_A] {
                if is_players(runner, side) {
                    point_at_nearest(runner, side);
                }
            }
        }
        runner.step();
    }
    runner.conclusion()
}

fn is_players(runner: &BattleRunner, side: Side) -> bool {
    runner.units.live().any(|u| runner.units.get(u).side == side && runner.units.get(u).human)
}
