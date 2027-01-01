//! C458, on the castles `stnfield.pl8` ships: a Modern garrison's bows ordered at an enemy outside stay inside.

use super::*;
use l2_sim::castle;
use l2_sim::siege::SURFACE_RAMPART_WALK;
use l2_sim::terrain::DIM;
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

/// Ablate `inside_the_wall` in `BattleRunner::command`, and men sent at some cells of the wall or the keep walk out through the gate.
#[test]
fn a_garrison_sent_at_its_own_wall_stays_inside_at_every_level() {
    let s = sheets!();
    for level in 0..5u8 {
        let sheet = s.get(level).unwrap();
        let raise = || {
            let muster = |troops, owner| Muster { troops, owner, human: true, mercenaries: None };
            let (foes, bows) = (muster(&[(Troop::Swordsmen, 50u32)][..], 1), muster(&[(Troop::Archers, 50u32), (Troop::Swordsmen, 50)][..], 2));
            BattleRunner::deploy_siege_on_sheet(castle::build(level, sheet), &castle::tables(sheet), 77, foes, bows, level)
        };
        let r = raise();
        let wall: Vec<usize> = (0..r.field.cells.len()).filter(|&c| r.field.cells[c].surface >= SURFACE_RAMPART_WALK && r.field.cells[c].impassable()).collect();
        assert!(!wall.is_empty(), "level {level}");
        let men: Vec<usize> = (0..r.fighters.len()).filter(|&i| r.fighters[i].side == SIDE_A).collect();
        let ids: Vec<u8> = men.iter().map(|&m| m as u8).collect();
        for &c in wall.iter().step_by(wall.len().div_ceil(20)) {
            let mut r = raise();
            let at = ((c % DIM) as u8, (c / DIM) as u8);
            r.command(2, &ids, Verb::Move, at, None, false).expect("the order is taken");
            for _ in 0..500 {
                r.step();
                let out = |m: &&usize| r.field.at(r.fighters[**m].x as usize, r.fighters[**m].y as usize).surface < SURFACE_RAMPART_WALK;
                assert_eq!(men.iter().filter(out).count(), 0, "level {level}, sent at {at:?}: men outside at frame {}", r.tick);
            }
        }
    }
}
