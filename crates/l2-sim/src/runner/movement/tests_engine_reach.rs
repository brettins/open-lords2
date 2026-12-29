//! B340, `Quirk::EnginesCannotBeReached`: `Cell_TryEnter` (`0x00490A44`, `00490000.c:286`) keeps every man off the
//! `0x80` round a siege engine; fixed, an enemy's engine is walked up to and broken.

use crate::pathfind::{chebyshev, Pos};
use crate::runner::movement::{of, place};
use crate::runner::*;
use crate::Troop;
use l2_net::Quirk;

/// A parked `engine` at (30, 30) and swordsmen at (30, 36), both orders given by hand.
fn sent_at(engine: Troop, fixed: bool) -> (BattleRunner, usize, usize) {
    let mut r = BattleRunner::deploy(blank_field(), &[(engine, 1)], &[(Troop::Swordsmen, 1)]);
    r.ai.quirks.set_reproduced(Quirk::EnginesCannotBeReached, !fixed);
    let (e, man) = (of(&r, engine), of(&r, Troop::Swordsmen));
    move_engine(&mut r, e, 30, 30);
    place(&mut r, man, 30, 36);
    for i in [e, man] {
        r.fighters[i].target = (r.fighters[i].x, r.fighters[i].y);
        r.sim.figures[r.fighters[i].sim].unit = 0;
    }
    r.fighters[man].target = (30, 30);
    (r, e, man)
}

fn move_engine(r: &mut BattleRunner, e: usize, x: u8, y: u8) {
    r.field.mark_engine(r.fighters[e].x, r.fighters[e].y, false);
    place(r, e, x, y);
    r.field.mark_engine(x, y, true);
}

fn beside(r: &BattleRunner, a: usize, b: usize) -> bool {
    chebyshev(r.fighters[a].pos(), r.fighters[b].pos()) == 1
}

fn run(r: &mut BattleRunner, frames: u32, e: usize, man: usize) {
    for _ in 0..frames {
        r.step_one(man);
        r.step_one(e);
    }
}

/// Ablation: `no_entry` for `no_entry_for` in `enter_cell`.
#[test]
fn a_man_sent_at_an_enemy_engine_breaks_it_only_when_fixed() {
    for engine in [Troop::BatteringRams, Troop::SiegeTowers, Troop::Catapults] {
        for fixed in [false, true] {
            let (mut r, e, man) = sent_at(engine, fixed);
            let mut reached = false;
            for _ in 0..4000 {
                r.step_one(man);
                r.step_one(e);
                reached |= beside(&r, man, e);
            }
            assert_eq!(reached, fixed, "{engine:?}: he stands beside it");
            assert_eq!(!r.is_alive(e), fixed, "{engine:?}: and breaks it");
        }
    }
}

/// Ablation: `engine.owner != man.owner` in `may_reach_engine`, or the `is_none` in `no_entry_for`.
#[test]
fn his_own_sides_engine_still_keeps_him_off() {
    let (mut r, e, man) = sent_at(Troop::BatteringRams, true);
    let near = 31 * DIM + 30;
    assert!(!r.no_entry_for(man, near), "an enemy's ram");
    let mine = r.sim.figures[r.fighters[man].sim].owner;
    let theirs = std::mem::replace(&mut r.sim.figures[r.fighters[e].sim].owner, mine);
    assert!(r.no_entry_for(man, near), "his own ram");
    r.sim.figures[r.fighters[e].sim].owner = theirs;
    r.fighters[e].troop = Troop::Swordsmen;
    assert!(r.no_entry_for(man, near), "a mark no engine made");
}

/// Ablation: `any` for `all` in `no_entry_for`.
#[test]
fn a_cell_under_both_sides_engines_keeps_him_off() {
    let own = [(Troop::Swordsmen, 1), (Troop::Catapults, 1)];
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::BatteringRams, 1)], &own);
    r.ai.quirks.set_reproduced(Quirk::EnginesCannotBeReached, false);
    let (ram, own, man) = (of(&r, Troop::BatteringRams), of(&r, Troop::Catapults), of(&r, Troop::Swordsmen));
    move_engine(&mut r, ram, 30, 30);
    move_engine(&mut r, own, 30, 32);
    r.fighters[man].target = (30, 30);
    assert!(!r.no_entry_for(man, 29 * DIM + 30), "the ram's alone");
    assert!(r.no_entry_for(man, 31 * DIM + 30), "under both");
}

/// `FUN_004904EC` (`0x004904EC`). Ablation: `no_entry` for `no_entry_for` in `side_step_cell_is_free`.
#[test]
fn he_side_steps_in_beside_the_engine_only_when_fixed() {
    for fixed in [false, true] {
        let (mut r, e, man) = sent_at(Troop::BatteringRams, fixed);
        place(&mut r, man, 30, 32);
        for (x, y) in [(29, 32), (31, 32), (29, 33), (30, 33), (31, 33), (30, 31)] {
            r.blocked[y * DIM + x] = true;
        }
        r.fighters[man].target = (30, 31);
        r.request_path(man);
        assert_eq!(beside(&r, man, e), fixed);
    }
}

/// `Cell_TryEnter` (`0x00490A44`) answers a besieger 5 at a wall cell (`00490000.c:304`), state 6. Ablation: `no_entry` for
/// `no_entry_for` in `strike_castle`; he walks onto the wall.
#[test]
fn a_wall_cell_beside_an_enemy_engine_is_struck_and_not_walked_onto() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Catapults, 1)]);
    r.ai.quirks.set_reproduced(Quirk::EnginesCannotBeReached, false);
    r.siege.is_siege = true;
    let man = r.fighters.iter().position(|f| f.side == SIDE_B).unwrap();
    assert_eq!(r.fighters[man].troop, Troop::Swordsmen);
    move_engine(&mut r, 1 - man, 30, 30);
    place(&mut r, man, 30, 32);
    r.fighters[man].target = (30, 30);
    r.field.cells[31 * DIM + 30].flags |= crate::siege::FLAG_WALL;
    r.enter(man, Pos::new(30, 31));
    assert!(matches!(r.sim.figures[r.fighters[man].sim].state, State::AttackingWall(_)));
    assert_eq!(r.fighters[man].y, 32);
}

/// Ablation: `engine.is_alive()` in `may_reach_engine`.
#[test]
fn a_wreck_keeps_him_off_until_it_is_cleared() {
    let (mut r, e, man) = sent_at(Troop::BatteringRams, true);
    let sim = r.fighters[e].sim;
    r.sim.figures[sim].men = 0;
    assert!(r.no_entry_for(man, 31 * DIM + 30));
}

/// `Path_BuildBlockedMap` (`0x00471F45`) marks the cells round every engine. Ablation: `may_reach_engine` in
/// `request_path_with`, or its test of the destination.
#[test]
fn he_is_routed_up_to_the_engine_he_is_sent_at_and_round_any_other() {
    let near_ram = |p: &Pos| chebyshev(*p, Pos::new(30, 30)) < 2;
    let (mut r, _, man) = sent_at(Troop::BatteringRams, true);
    // The far side of the ram, reached only by way of its own cells.
    for x in 29..=31 {
        r.blocked[28 * DIM + x] = true;
    }
    r.fighters[man].target = (30, 29);
    r.request_path_with(man, false);
    let path = &r.fighters[man].path;
    assert_eq!(path.first().map(|p| (p.x, p.y)), Some((30, 29)), "up to the ram he was sent at");
    r.fighters[man].hold = 0;
    r.fighters[man].target = (30, 24);
    r.request_path_with(man, false);
    assert!(!r.fighters[man].path.is_empty(), "a way past exists");
    assert!(!r.fighters[man].path.iter().any(near_ram), "round a ram he was not sent at");
}

/// `BattleMan_StateChase` (`0x00483E55`, `00480000.c:1658`) halts the engine in state 11 [V]; B340 fixed, it goes on.
/// Ablation: either `return false` in `retarget`.
#[test]
fn an_engine_whose_attacker_is_gone_keeps_its_destination() {
    for fixed in [false, true] {
        let (mut r, e, _) = sent_at(Troop::BatteringRams, fixed);
        r.fighters[e].target = (30, 20);
        r.sim.figures[r.fighters[e].sim].state = State::Chasing;
        assert!(!r.retarget(e));
        let here = (r.fighters[e].x, r.fighters[e].y);
        assert_eq!(r.fighters[e].target, if fixed { (30, 20) } else { here });
    }
}

/// `BattleMan_StateChase` (`0x00483E55`, `00480000.c:1658`) halts a pot of oil too, B340 fixed or not [V].
/// Ablations: `fire::is_engine`, then `drop_route`, in `retarget`.
#[test]
fn a_pot_of_oil_halts_where_it_is() {
    let (mut r, e, _) = sent_at(Troop::Oil, true);
    r.fighters[e].path = vec![Pos::new(30, 40)];
    r.fighters[e].target = (30, 45);
    r.sim.figures[r.fighters[e].sim].state = State::Chasing;
    r.retarget(e);
    assert_eq!(r.fighters[e].target, (r.fighters[e].x, r.fighters[e].y));
    assert!(r.fighters[e].path.is_empty());
}

fn walks_past(r: &mut BattleRunner, e: usize, man: usize) {
    r.fighters[man].target = (30, 24);
    for _ in 0..1000 {
        run(r, 1, e, man);
        assert!(!beside(r, man, e));
    }
    assert_eq!((r.fighters[man].x, r.fighters[man].y), (30, 24));
}

/// Ablation: the destination test in `may_reach_engine`; he is caught at (30, 31).
#[test]
fn a_man_sent_past_an_engine_walks_round_it() {
    let (mut r, e, man) = sent_at(Troop::BatteringRams, true);
    walks_past(&mut r, e, man);
}

/// The engine has moved on from the cell he was sent to. Ablation: `man.target == Some(e.sim)` in `may_reach_engine`.
#[test]
fn a_man_pointed_at_an_engine_meets_it_on_the_way() {
    let (mut r, e, man) = sent_at(Troop::BatteringRams, true);
    r.fighters[man].target = (30, 24);
    let sim = r.fighters[man].sim;
    r.sim.figures[sim].target = Some(r.fighters[e].sim);
    run(&mut r, 4000, e, man);
    assert!(!r.is_alive(e));
}

/// Ablation: the `else if` arm in `order_full`.
#[test]
fn an_order_elsewhere_forgets_the_engine_he_was_pointed_at() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::BatteringRams, 1)], &[(Troop::Swordsmen, 1)]);
    r.ai.quirks.set_reproduced(Quirk::EnginesCannotBeReached, false);
    let (e, man) = (of(&r, Troop::BatteringRams), of(&r, Troop::Swordsmen));
    let (unit, (x, y)) = (r.unit_of(man), (r.fighters[e].x, r.fighters[e].y));
    let pointed = |r: &BattleRunner| r.sim.figures[r.fighters[man].sim].target == Some(r.fighters[e].sim);
    r.order_full(unit, x, y, Some(e), false, Formation::Keep);
    assert!(pointed(&r));
    r.order_full(unit, 10, 10, None, false, Formation::Keep);
    assert!(!pointed(&r));
}

/// C362: bows would be pointed back at it each tick. Ablations: the `ordered_target` clear in the `else if` arm; its `Keep` test.
#[test]
fn a_bowman_ordered_elsewhere_forgets_the_engine_he_was_ordered_onto() {
    for forgets in [true, false] {
        let mut r = BattleRunner::deploy(blank_field(), &[(Troop::BatteringRams, 1)], &[(Troop::Archers, 1)]);
        r.ai.quirks.set_reproduced(Quirk::EnginesCannotBeReached, !forgets);
        let (e, man) = (of(&r, Troop::BatteringRams), of(&r, Troop::Archers));
        let (unit, (x, y)) = (r.unit_of(man), (r.fighters[e].x, r.fighters[e].y));
        r.order_full(unit, x, y, Some(e), false, Formation::Keep);
        r.order_formation(unit, Formation::Line);
        assert_eq!(r.units.ordered_by(unit), Some(r.fighters[e].sim), "re-formed where they stand");
        r.order_full(unit, 10, 10, None, false, Formation::Keep);
        assert_eq!(r.units.ordered_by(unit).is_none(), forgets);
    }
}

/// A bowman's `target` may be his own pick (`Missile_FindTarget`, `0x004956CC`). Ablation: the `WEAPON_CLASS` test in `may_reach_engine`.
#[test]
fn a_bowman_sent_past_the_engine_he_was_shooting_walks_round_it() {
    let (mut r, e, man) = sent_at(Troop::BatteringRams, true);
    let sim = r.fighters[man].sim;
    r.fighters[man].troop = Troop::Archers;
    r.sim.figures[sim].troop = Troop::Archers;
    r.sim.figures[sim].target = Some(r.fighters[e].sim);
    walks_past(&mut r, e, man);
}

/// Ablation: `|| reached` in `step_one`.
#[test]
fn an_idle_man_beside_an_engine_fights_it() {
    let (mut r, e, man) = sent_at(Troop::BatteringRams, true);
    place(&mut r, man, 30, 31);
    r.fighters[man].target = (30, 31);
    run(&mut r, 4000, e, man);
    assert!(!r.is_alive(e));
}

/// C352: a man whose chase is over, his last order's `+0x18D` still set. Ablation: `reached &&`, `!(reached && self.engine_to_meet(i))`
/// or the `just_ordered` line out of `step_one`.
#[test]
fn a_standing_man_beside_an_engine_fights_it_only_when_fixed() {
    for fixed in [false, true] {
        let (mut r, e, man) = sent_at(Troop::BatteringRams, fixed);
        place(&mut r, man, 30, 31);
        r.sim.figures[r.fighters[man].sim].state = State::Standing;
        r.fighters[man].just_ordered = true;
        run(&mut r, 4000, e, man);
        assert_eq!(!r.is_alive(e), fixed);
        assert_eq!((r.fighters[man].x, r.fighters[man].y), (30, 31));
    }
}

/// A man one level above the engine finds no enemy beside him; the original drives onto him (`FUN_00491B1F`, `00490000.c:876`) [V].
/// Ablation: the `may_be_stopped_by` arm in `engine_move`; the ram stands still for good.
#[test]
fn a_man_in_an_engines_way_fights_it_from_another_level() {
    let (mut r, e, man) = sent_at(Troop::BatteringRams, true);
    r.field.cells[31 * DIM..].iter_mut().for_each(|c| c.elevation = 1);
    place(&mut r, man, 30, 31);
    r.fighters[man].target = (30, 31);
    r.fighters[e].target = (30, 45);
    run(&mut r, 4000, e, man);
    assert!(!r.is_alive(e));
}

/// Ablation: the state test in `may_be_stopped_by`; the ram takes the swordsman out of the pikeman's duel.
#[test]
fn an_engine_waits_for_a_man_in_a_duel_with_another() {
    let foes = [(Troop::BatteringRams, 1), (Troop::Pikemen, 1)];
    let mut r = BattleRunner::deploy(blank_field(), &foes, &[(Troop::Swordsmen, 1)]);
    r.ai.quirks.set_reproduced(Quirk::EnginesCannotBeReached, false);
    let (e, pike, man) = (of(&r, Troop::BatteringRams), of(&r, Troop::Pikemen), of(&r, Troop::Swordsmen));
    move_engine(&mut r, e, 30, 30);
    place(&mut r, man, 30, 31);
    place(&mut r, pike, 31, 31);
    r.fighters[e].target = (30, 45);
    let (sword, pike) = (r.fighters[man].sim, r.fighters[pike].sim);
    r.sim.engage(sword, pike);
    r.step_one(e);
    assert_eq!(r.sim.figures[sword].opponent, Some(pike));
}
