//! The two shipped castles with a drawbridge, stormed by the AI: `Cell_TryEnter` (`0x00490A44`)
//! keeps every man off a cell flagged `0x40`, and the castle still falls.

use super::*;
use l2_sim::castle;
use l2_sim::siege::FLAG_DRAWBRIDGE;
use l2_sim::terrain::DIM;
use l2_sim::{BattleRunner, Muster, Troop, SIDE_B};

/// Ablations: `| crate::siege::FLAG_DRAWBRIDGE` out of `Cell::path_blocked` (a peasant stands on
/// the raised bridge at level 4); the same term out of `engine_edge` (no gate opened).
#[test]
fn castles_of_levels_three_and_four_fall_with_no_man_on_the_raised_bridge() {
    let s = sheets!();
    for level in 3..=4u8 {
        let sheet = s.get(level).unwrap();
        let mut r = BattleRunner::deploy_siege_on_sheet(
            castle::build(level, sheet),
            &castle::tables(sheet),
            123,
            Muster {
                troops: &[
                    (Troop::Peasants, 448u32),
                    (Troop::Swordsmen, 300),
                    (Troop::Knights, 100),
                    (Troop::Catapults, 2),
                    (Troop::BatteringRams, 2),
                ],
                owner: 1,
                human: false,
                mercenaries: None,
            },
            Muster {
                troops: &[(Troop::Archers, 150u32), (Troop::Swordsmen, 100)],
                owner: 2,
                human: true,
                mercenaries: None,
            },
            level,
        );
        let end = loop {
            r.step();
            for f in &r.fighters {
                let on = r.field.cells[f.y as usize * DIM + f.x as usize].flags;
                assert_eq!(on & FLAG_DRAWBRIDGE, 0, "level {level}, frame {}: {:?}", r.tick, f.troop);
            }
            if let Some(end) = r.conclusion() {
                break end;
            }
            assert!(r.tick < 60_000, "level {level}: no end");
        };
        assert_eq!(end.winner, SIDE_B, "level {level}");
        assert!(r.siege.gate_breached, "level {level}: the rams opened the gate");
    }
}
