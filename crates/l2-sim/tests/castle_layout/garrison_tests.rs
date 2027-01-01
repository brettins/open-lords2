//! C458, on the castles `stnfield.pl8` ships: a Modern garrison's bows ordered at an enemy outside stay inside.

use super::*;
use l2_sim::castle;
use l2_sim::siege::SURFACE_RAMPART_WALK;
use l2_sim::{BattleRunner, Muster, Troop, Verb, SIDE_A};

/// Ablate `place_inside` in `order_with`, or the `attack_move` line in `run_verb`, and men walk out through the gate.
#[test]
fn a_garrison_ordered_to_shoot_stays_inside_at_every_level() {
    let s = sheets!();
    for level in 0..5u8 {
        let sheet = s.get(level).unwrap();
        for (bows, far) in [(Troop::Archers, false), (Troop::Crossbowmen, true)] {
            let muster = |troops, owner| Muster { troops, owner, human: true, mercenaries: None };
            let mut r = BattleRunner::deploy_siege_on_sheet(
                castle::build(level, sheet),
                &castle::tables(sheet),
                77,
                muster(&[(Troop::Swordsmen, 100u32), (Troop::Catapults, 1)][..], 1),
                muster(&[(bows, 80u32)][..], 2),
                level,
            );
            let foes = (0..r.fighters.len()).filter(|&i| r.fighters[i].side != SIDE_A);
            let enemy = if far { foes.last() } else { foes.min() }.unwrap();
            let men: Vec<usize> = (0..r.fighters.len()).filter(|&i| r.fighters[i].side == SIDE_A && r.fighters[i].troop == bows).collect();
            let out = |r: &BattleRunner, m: usize| r.field.at(r.fighters[m].x as usize, r.fighters[m].y as usize).surface < SURFACE_RAMPART_WALK;
            assert!(!men.iter().any(|&m| out(&r, m)), "level {level}: raised inside");
            let ids: Vec<u8> = men.iter().map(|&m| m as u8).collect();
            let at = (r.fighters[enemy].x, r.fighters[enemy].y);
            r.command(2, &ids, Verb::AttackMove, at, Some(enemy), false).expect("the order is taken");
            for _ in 0..1_500 {
                r.step();
                let gone = men.iter().filter(|&&m| out(&r, m)).count();
                assert_eq!(gone, 0, "level {level} {bows:?}: men outside at frame {}", r.tick);
            }
        }
    }
}
