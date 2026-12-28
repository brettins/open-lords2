//! Whom a man notices beside him: `Melee_AdjacentEnemyDir` (`0x004972F9`, `00490000.c:2959-2966`). #498

use crate::figure::State;
use crate::runner::movement::place;
use crate::runner::*;
use crate::Troop;

fn of(r: &BattleRunner, troop: Troop) -> usize {
    r.fighters.iter().position(|f| f.troop == troop).unwrap()
}

fn meet(enemy: Troop, at: (u8, u8), beside: (u8, u8)) -> (BattleRunner, usize, usize) {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(enemy, 1)]);
    let (man, foe) = (of(&r, Troop::Swordsmen), of(&r, enemy));
    place(&mut r, man, at.0 as _, at.1 as _);
    place(&mut r, foe, beside.0 as _, beside.1 as _);
    r.fighters[man].target = (at.0 + 20, at.1);
    (r, man, foe)
}

fn fights(r: &mut BattleRunner, man: usize) -> bool {
    r.step_one(man);
    r.sim.figures[r.fighters[man].sim].state == State::Melee
}

/// `elevation ==`, `:2965` `[V]`. Ablation: the height test in `enemies_beside`.
#[test]
fn a_man_passes_an_enemy_beside_him_on_another_level() {
    for (level, notices) in [(0, true), (1, false), (4, false)] {
        let (mut r, man, foe) = meet(Troop::Pikemen, (30, 30), (30, 31));
        let f = &r.fighters[foe];
        let c = f.y as usize * DIM + f.x as usize;
        r.field.cells[c].elevation = level;
        assert_eq!(fights(&mut r, man), notices, "{level} up");
    }
}

/// `0 < x && 0 < y && x < 0x4f && y < 0x4f`, `:2959` `[V]`. Ablation: `inside` in `enemies_beside`.
#[test]
fn a_man_on_the_outermost_row_or_column_notices_nobody() {
    for (at, beside, notices) in [
        ((30, 0), (30, 1), false),
        ((30, 79), (30, 78), false),
        ((0, 30), (0, 31), false),
        ((30, 1), (30, 0), true),
        ((30, 78), (30, 79), true),
    ] {
        let (mut r, man, _) = meet(Troop::Pikemen, at, beside);
        assert_eq!(fights(&mut r, man), notices, "{at:?}");
    }
    let (mut r, man, _) = meet(Troop::Pikemen, (79, 30), (79, 31));
    r.fighters[man].target = (60, 30);
    assert!(!fights(&mut r, man));
}

/// No test of troop type stands in the scan `[V]`. Ablation: `engines` in `adjacent_enemy`.
#[test]
fn a_walking_man_turns_on_an_engine_beside_him() {
    for engine in [Troop::Catapults, Troop::SiegeTowers, Troop::BatteringRams] {
        let (mut r, man, foe) = meet(engine, (30, 30), (30, 31));
        assert!(fights(&mut r, man), "{engine:?}");
        assert_eq!(r.sim.figures[r.fighters[man].sim].opponent, Some(r.fighters[foe].sim));
    }
}

/// State 5 never scans (`BattleMan_StateIdle` `0x004832EA`), nor does the first step after an order (`+0x18D`, `:2959`) `[V]`.
/// An archer in state 17 does not either while his target is in range (`0x00484BF9`, `00480000.c:2042`) `[V]`.
/// Ablations: each term of `engines` in `step_one`; `sees_neighbours` in `enemy_to_meet`.
#[test]
fn an_idle_man_one_just_ordered_and_an_archer_shooting_leave_an_engine_alone() {
    let (mut r, man, _) = meet(Troop::BatteringRams, (30, 30), (30, 31));
    r.fighters[man].target = (30, 30);
    assert!(!fights(&mut r, man), "idle");
    let (mut r, man, _) = meet(Troop::BatteringRams, (30, 30), (30, 31));
    r.fighters[man].just_ordered = true;
    assert!(!fights(&mut r, man), "just ordered");
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Archers, 1)], &[(Troop::BatteringRams, 1), (Troop::Pikemen, 1)]);
    let (man, ram, far) = (of(&r, Troop::Archers), of(&r, Troop::BatteringRams), of(&r, Troop::Pikemen));
    place(&mut r, man, 30, 30);
    place(&mut r, ram, 30, 31);
    place(&mut r, far, 36, 30);
    let (sim, target) = (r.fighters[man].sim, r.fighters[far].sim);
    r.sim.figures[sim].state = State::Shooting;
    r.sim.figures[sim].target = Some(target);
    assert!(!fights(&mut r, man), "shooting");
    assert_eq!((r.sim.figures[sim].state, r.sim.figures[sim].target), (State::Shooting, Some(target)));
}

/// `g_cellNeighbourOffsets` (`0x004D8588`) is in facing order, so east comes before west `[V]`. Ablation: `.rev()` on `FACING_DELTA`.
#[test]
fn a_man_between_two_enemies_takes_the_first_in_facing_order() {
    let sides = (&[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 1), (Troop::Macemen, 1)]);
    let mut r = BattleRunner::deploy(blank_field(), sides.0, sides.1);
    let (man, west, east) = (of(&r, Troop::Swordsmen), of(&r, Troop::Pikemen), of(&r, Troop::Macemen));
    place(&mut r, man, 30, 30);
    place(&mut r, west, 29, 30);
    place(&mut r, east, 31, 30);
    r.fighters[man].target = (30, 10);
    assert!(fights(&mut r, man));
    assert_eq!(r.sim.figures[r.fighters[man].sim].opponent, Some(r.fighters[east].sim));
}
