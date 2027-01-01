//! `UnitOrder_SiegeAttRam` (`0x0048DFBB`) sends the rams back to where they were raised once the gate
//! is open: `Order_ToSecondTarget` (`0x0048B546`) to `dest2X`/`dest2Y` (`00480000.c:283-284`). #458

use super::*;
use l2_sim::castle;
use l2_sim::{BattleRunner, Muster, Troop};

fn ram_units(r: &BattleRunner) -> Vec<usize> {
    let mut units: Vec<usize> = r
        .fighters
        .iter()
        .filter(|f| f.troop == Troop::BatteringRams && r.sim.figures[f.sim].is_alive())
        .map(|f| r.sim.figures[f.sim].unit as usize)
        .collect();
    units.dedup();
    units
}

/// Ablation: the `set_target` line of `World::to_second_target`; the rams stay at the gate, 15 rows off.
#[test]
fn the_rams_drive_back_to_where_they_started_once_the_gate_is_open() {
    let s = sheets!();
    for level in 3..=4u8 {
        let sheet = s.get(level).unwrap();
        let mut r = BattleRunner::deploy_siege_on_sheet(
            castle::build(level, sheet),
            &castle::tables(sheet),
            4, // C405, C462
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
                troops: &[(Troop::Archers, 100u32), (Troop::Swordsmen, 50)],
                owner: 2,
                human: true,
                mercenaries: None,
            },
            level,
        );
        let rams = ram_units(&r);
        assert_eq!(rams.len(), 1, "both rams are one unit");
        let raised: Vec<(i16, i16)> = rams.iter().map(|&u| (r.units.get(u).x, r.units.get(u).y)).collect();
        let away = |r: &BattleRunner, i: usize| {
            let u = r.units.get(rams[i]);
            (u.x - raised[i].0).abs().max((u.y - raised[i].1).abs())
        };
        while !r.siege.gate_breached {
            r.step();
            assert!(r.tick < 60_000 && r.conclusion().is_none(), "level {level}: the gate never opened");
        }
        // a unit's place is the middle of its rams (`BattleUnit_Recentre` `0x004891AD`), and one ram can still be on its way when the other breaks the gate
        let front = r.fighters.iter().filter(|f| f.troop == Troop::BatteringRams && r.sim.figures[f.sim].is_alive()).map(|f| f.y).min();
        assert!(front.is_some_and(|y| raised.iter().all(|&(_, y0)| y0 - i16::from(y) >= 10)), "level {level}: at the gate, row {front:?}");
        let mut home = vec![false; rams.len()];
        while home.contains(&false) {
            r.step();
            assert!(r.tick < 60_000 && r.conclusion().is_none(), "level {level}: over at frame {}, home {home:?}", r.tick);
            for (i, h) in home.iter_mut().enumerate() {
                *h |= away(&r, i) <= 3;
            }
        }
    }
}
