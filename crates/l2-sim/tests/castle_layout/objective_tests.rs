//! Where `Order_ToCastleObjective` (`0x0048BFF9`) sends a unit at a campaign castle.

use super::*;
use l2_sim::ai::Action;
use l2_sim::siege::{FLAG_KEEP, FLAG_WALL};
use l2_sim::terrain::DIM;
use l2_sim::{castle, BattleRunner, Muster, Troop};

fn siege(s: &CastleSheets, level: u8, human: bool) -> BattleRunner {
    let sheet = s.get(level).unwrap();
    let men = |troops, owner, human| Muster { troops, owner, human, mercenaries: None };
    BattleRunner::deploy_siege_on_sheet(
        castle::build(level, sheet),
        &castle::tables(sheet),
        1000,
        men(&[(Troop::Peasants, 163), (Troop::Swordsmen, 150), (Troop::Archers, 90)], 1, human),
        men(&[(Troop::Archers, 80)], 2, true),
        level,
    )
}

/// `DAT_00553274` is the first keep cell, or the cell north of it for a player's attack (`00470000.c:5241-5250`), and
/// `DAT_00553EE4` the cell a row north and one east of the first wall (`:5269-5270`) `[V]`.
/// Ablation: `DIM` for either attacker in `ai_field`.
#[test]
fn the_two_cells_follow_the_keep_the_wall_and_the_attacker() {
    let s = sheets!();
    for level in 0..=4u8 {
        for human in [false, true] {
            let r = siege(&s, level, human);
            let first = |flag: u8| r.field.cells.iter().position(|c| c.flags & flag != 0);
            let keep = first(FLAG_KEEP).unwrap() - if human { DIM } else { 0 };
            let wall = first(FLAG_WALL).map_or(0, |c| c - (DIM - 1));
            assert_eq!(r.ai_field.castle_objective, [keep, wall], "level {level}, a player attacks: {human}");
        }
    }
}

/// C388: a player's siege that goes to the computer in mid-battle takes the computer's cell. `[D]` ours.
/// Ablation: `castle_objective[0] = cell` in `set_commander`.
#[test]
fn a_siege_handed_to_the_computer_takes_the_computers_keep_cell() {
    let s = sheets!();
    for level in 0..=4u8 {
        let mut r = siege(&s, level, true);
        r.set_commander(l2_sim::SIDE_B, false);
        assert_eq!(r.ai_field.castle_objective, siege(&s, level, false).ai_field.castle_objective, "level {level}");
    }
}

/// With no gap in the wall a computer's besiegers go to `DAT_00553EE4`, unless `DAT_0056D590` is 13 (`00480000.c:4896-4902`);
/// a campaign holds 0 there (`00490000.c:3273`) `[V]`. Ablation: `castle_index = 13` in `ai_field`.
#[test]
fn a_computers_besiegers_go_to_the_wall_until_it_has_a_gap() {
    let s = sheets!();
    for level in [1u8, 2] {
        let mut r = siege(&s, level, false);
        let mut sent = 0;
        while sent < 5 && r.tick < 20_000 && r.ai.ramparts_breached == 0 {
            r.step();
            for u in r.units.live().filter(|&u| r.units.get(u).owner == 1) {
                if r.ai.last_action[u] == Action::ToCastleObjective(0) {
                    let at = r.units.get(u);
                    let cell = at.target_y as usize * DIM + at.target_x as usize;
                    assert_eq!(cell, r.ai_field.castle_objective[1], "level {level}, tick {}", r.tick);
                    sent += 1;
                }
            }
        }
        assert!(sent > 0, "level {level}: nobody was sent");
    }
}
