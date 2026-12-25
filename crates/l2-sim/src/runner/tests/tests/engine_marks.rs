#![allow(unused_imports)]
use super::*;
use super::super::*;
use crate::terrain::flag::BLOCKED;

fn with_engine() -> (BattleRunner, usize, (u8, u8)) {
    let r = BattleRunner::deploy(blank_field(), &[(Troop::Catapults, 1)], &[(Troop::Peasants, 4)]);
    let e = r.fighters.iter().position(|f| f.troop == Troop::Catapults).unwrap();
    let at = (r.fighters[e].x, r.fighters[e].y);
    (r, e, at)
}

fn marked(r: &BattleRunner, x: u8, y: u8) -> bool {
    r.field.cells[y as usize * DIM + x as usize].flags & BLOCKED != 0
}

/// BattleUnit_Create 0x00480662 00480000.c:228 FUN_0049207E; Path_BuildTerrainTemplate 0x00471C1F
/// reads `0x10` and `0x40`, not `0x80`. Ablation: the `mark_engine` in `raise`, or
/// `impassable` in `rebuild_blocked`.
#[test]
fn a_raised_engine_marks_its_three_by_three_and_not_the_path_map() {
    let (mut r, _, (x, y)) = with_engine();
    r.rebuild_blocked();
    for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (0, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
        let (cx, cy) = ((x as i32 + dx) as u8, (y as i32 + dy) as u8);
        assert!(marked(&r, cx, cy), "({cx}, {cy}) is under the engine");
        assert!(!r.blocked[cy as usize * DIM + cx as usize], "and the path map ignores it");
    }
    assert!(!marked(&r, x, y - 2), "deploy spaces engines along the row, not across it");
}

/// FUN_00491B1F 0x00491B1F 00490000.c:830 clears the old 3 x 3, :879 marks the new.
/// Ablation: either `mark_engine` in `enter_cell`.
#[test]
fn the_marks_follow_the_engine() {
    let (mut r, e, (x, y)) = with_engine();
    r.enter(e, Pos::new(x, y - 1));
    assert_eq!((r.fighters[e].x, r.fighters[e].y), (x, y - 1), "the step was taken");
    assert!(!marked(&r, x, y + 1), "the trailing row is cleared");
    assert!(marked(&r, x, y - 2), "the leading row is marked");
}

/// Cell_TryEnter 0x00490A44 00490000.c:286 refuses `flags & 0x90`.
/// Ablation: `enter_cell` reading the path map alone.
#[test]
fn a_man_will_not_step_under_an_engine() {
    let (mut r, _, (x, y)) = with_engine();
    let m = r.fighters.iter().position(|f| f.troop == Troop::Peasants).unwrap();
    let old = r.fighters[m].y as usize * DIM + r.fighters[m].x as usize;
    r.occupant[old] = None;
    (r.fighters[m].x, r.fighters[m].y) = (x, y - 2);
    r.occupant[(y as usize - 2) * DIM + x as usize] = Some(m as u16);
    r.enter(m, Pos::new(x, y - 1));
    assert_eq!((r.fighters[m].x, r.fighters[m].y), (x, y - 2));
}

/// Missile_Step 0x00492C8B 00490000.c:1240 stops an arrow on an engine's `0x80` (#42).
/// Ablation: the `mark_engine` in `raise`.
#[test]
fn an_arrow_is_stopped_beside_an_engine() {
    let (mut r, _, (x, y)) = with_engine();
    let slot =
        crate::missile::spawn(&mut r.missiles, 2, WeaponClass::Bow, 0, (x + 5, y), (x - 5, y), 50, 0).unwrap();
    let m = r.missiles.get_mut(slot);
    (m.cell_x, m.cell_y, m.blocked_ticks) = ((x + 1).into(), y.into(), crate::missile::BLOCKED_LIMIT);
    assert!(!r.missile_blocked_tests(slot));
}

/// BattleMan_StateEngineDead 0x00484B89 ends in BattleMan_Destroy 0x0046EBE4, which clears the
/// 3 x 3. Ablation: the `mark_engine` in `state_dead`.
#[test]
fn a_dead_engines_marks_go_with_its_wreck() {
    let (mut r, e, (x, y)) = with_engine();
    let sim = r.fighters[e].sim;
    (r.sim.figures[sim].men, r.sim.figures[sim].state) = (0, State::Dead);
    r.run(r.fighters[e].corpse_frames() as u32 / 2);
    assert!(marked(&r, x, y - 1), "the wreck still stands");
    r.run(r.fighters[e].corpse_frames() as u32);
    assert!(!marked(&r, x, y - 1), "and its marks went with it");
}

/// Cell_TryEnter 0x00490A44 00490000.c:285 tests `0x90` only when the cell holds no figure, so
/// a man stepping at an enemy engine reaches the 999 arm. Ablation: `no_entry` before `occupant`.
#[test]
fn a_man_still_steps_at_an_enemy_engine() {
    let (mut r, e, (x, y)) = with_engine();
    let m = r.fighters.iter().position(|f| f.troop == Troop::Peasants).unwrap();
    let old = r.fighters[m].y as usize * DIM + r.fighters[m].x as usize;
    r.occupant[old] = None;
    (r.fighters[m].x, r.fighters[m].y) = (x, y - 1);
    r.occupant[(y as usize - 1) * DIM + x as usize] = Some(m as u16);
    r.enter(m, Pos::new(x, y));
    assert_eq!(r.sim.figures[r.fighters[m].sim].state, State::Melee, "stepped at {e}");
}
