//! A body holds its cell until `BattleMan_Destroy` (`0x0046EBE4`, `00460000.c:8854`). C405, C406

use crate::figure::State;
use crate::runner::combat::tests_wall::state;
use crate::runner::movement::{of, place};
use crate::runner::*;
use crate::Troop;

fn kill(r: &mut BattleRunner, i: usize) {
    let f = &mut r.sim.figures[r.fighters[i].sim];
    f.men = 0;
    f.state = State::Dead;
}

/// Ablation: the `destroy_fighter` call in `state_dead`; then clear it where `anim` becomes `Dying`.
#[test]
fn a_body_holds_its_cell_for_its_eighty_frames() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 2)]);
    let body = of(&r, Troop::Pikemen);
    place(&mut r, body, 60, 60);
    kill(&mut r, body);
    for frame in 1..=80 {
        r.step();
        assert_eq!(r.occupant_of(60, 60), Some(body), "frame {frame}");
    }
    r.step();
    assert_eq!(r.occupant_of(60, 60), None);
}

/// `Melee_AdjacentEnemyDir` (`0x004972F9`, `00490000.c:2959-2966`) tests no state, and `BattleMan_Step` (`:6473-6502`) asks once.
/// Ablation: the `held_by_body` call in `step_one`.
#[test]
fn a_man_is_held_by_the_body_beside_him_and_misses_the_enemy_after_it() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 1), (Troop::Peasants, 1)]);
    let (man, body, foe) = (of(&r, Troop::Swordsmen), of(&r, Troop::Pikemen), of(&r, Troop::Peasants));
    place(&mut r, man, 20, 20);
    place(&mut r, body, 20, 19);
    place(&mut r, foe, 20, 21);
    r.fighters[man].target = (40, 20);
    kill(&mut r, body);
    for _ in 0..50 {
        r.step_one(man);
        assert_ne!(state(&r, man), State::Melee, "the body is north of him, the enemy south");
        assert_eq!(r.fighters[man].x, 20);
    }
    r.occupant[19 * DIM + 20] = None;
    for _ in 0..20 {
        r.step_one(man);
    }
    assert_eq!(state(&r, man), State::Melee, "the body is gone");
}

/// `BattleMan_FireMissile` (`0x00483337`, `:1477`) shoots while `owner != 0`. Ablation: `state == State::Dead` for `owner == 0` in `reload_tick`.
#[test]
fn an_archer_shoots_at_a_man_who_died_since_he_was_picked() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Archers, 1)], &[(Troop::Pikemen, 1)]);
    let (man, foe) = (of(&r, Troop::Archers), of(&r, Troop::Pikemen));
    place(&mut r, man, 20, 20);
    place(&mut r, foe, 20, 28);
    r.fighters[man].target = (20, 20);
    let sim = r.fighters[man].sim;
    let shot = |r: &BattleRunner| r.missiles.iter().any(|(_, m)| m.is_live());
    while r.sim.figures[sim].target.is_none() {
        r.step_one(man);
    }
    assert!(!shot(&r));
    kill(&mut r, foe);
    for _ in 0..12 {
        r.step_one(man);
    }
    assert!(shot(&r));
}

/// `BattleMan_StateDelay` (`0x00482F91`, `:1305`): `5 < delay`. Ablations: the `fire_tick` there; `> 5` as `> 0`; the count on every frame.
#[test]
fn a_waiting_archer_goes_on_shooting_until_five_counts_are_left() {
    for (delay, counts) in [(100u8, 380u16), (5, 0)] {
        let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Archers, 1)], &[(Troop::Pikemen, 1)]);
        let man = of(&r, Troop::Archers);
        place(&mut r, man, 20, 20);
        let foe = of(&r, Troop::Pikemen);
        place(&mut r, foe, 20, 70);
        r.fighters[man].target = (40, 20);
        r.fighters[man].delay = delay;
        let sim = r.fighters[man].sim;
        let mut counted = 0;
        for _ in 0..u32::from(delay) * WAIT_CLOCK {
            let was = r.sim.figures[sim].reload_counter;
            r.step_one(man);
            r.tick += 1;
            counted += u16::from(r.sim.figures[sim].reload_counter != was);
        }
        assert_eq!((counted, r.fighters[man].delay), (counts, 0));
    }
}

/// `holdIt`, `00480000.c:6516-6517`. Ablation: step `hold` in `step_one`.
#[test]
fn the_wait_between_two_searches_does_not_run_while_he_stands_in_state_1() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 1)]);
    let man = of(&r, Troop::Swordsmen);
    (r.fighters[man].hold, r.fighters[man].delay) = (64, 20);
    for _ in 0..20 {
        r.step_one(man);
    }
    assert_eq!(r.fighters[man].hold, 64);
    r.fighters[man].target = (r.fighters[man].x, r.fighters[man].y + 20);
    r.request_path(man);
    assert_eq!((r.fighters[man].hold, r.fighters[man].path.len()), (63, 0));
}

/// `Battle_UpdateAllMen` (`0x004822ED`, `00480000.c:873-883`). Ablation: `is_alive` for `owner == 0` in `recount_siege`.
#[test]
fn a_wreck_and_a_body_count_until_they_are_cleared() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Catapults, 1)]);
    r.siege.is_siege = true;
    let (man, engine) = (of(&r, Troop::Swordsmen), of(&r, Troop::Catapults));
    assert_eq!(r.fighters[man].side, SIDE_B, "the first army is the attacker");
    let at = r.fighters[man].y as usize * DIM + r.fighters[man].x as usize;
    r.field.cells[at].surface = crate::siege::SURFACE_BAILEY;
    r.recount_siege();
    let engines = r.ai.siege_engine_count;
    for i in [man, engine] {
        kill(&mut r, i);
    }
    r.recount_siege();
    assert_eq!((r.ai.siege_engine_count, r.ai.attackers_on_wall), (engines, 1));
    for i in [man, engine] {
        r.sim.figures[r.fighters[i].sim].owner = 0;
    }
    r.recount_siege();
    assert_eq!((r.ai.siege_engine_count, r.ai.attackers_on_wall), (engines - 1, 0));
}

/// `Cell_TryEnterEngine` (`0x00490C59`) has no 999 for a body. Ablation: `is_engine` in `body_met_first`.
#[test]
fn a_siege_engine_rolls_on_past_a_body_beside_it() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Catapults, 1)], &[(Troop::Pikemen, 1)]);
    let (engine, body) = (of(&r, Troop::Catapults), of(&r, Troop::Pikemen));
    place(&mut r, engine, 20, 20);
    place(&mut r, body, 19, 20);
    r.fighters[engine].target = (40, 20);
    kill(&mut r, body);
    for _ in 0..200 {
        r.step_one(engine);
    }
    assert!(r.fighters[engine].x > 20);
}

/// `BattleMan_StateDelay` (`0x00482F91`) calls `BattleMan_FireMissile`, which never copies `targetCell`; `:2061` is state 17's own shot.
/// Ablation: `state == State::Shooting` for `closing` in `loose_from`.
#[test]
fn an_archer_waiting_on_his_way_to_a_wood_shoots_ordinary_arrows() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Archers, 1)], &[(Troop::Pikemen, 1)]);
    let (man, foe) = (of(&r, Troop::Archers), of(&r, Troop::Pikemen));
    place(&mut r, man, 20, 20);
    place(&mut r, foe, 20, 30);
    let (unit, sim) = (r.unit_of(man), r.fighters[man].sim);
    r.units.get_mut(unit).target_cell = 1234;
    r.sim.figures[sim].state = State::Shooting;
    r.fighters[man].delay = 100;
    let live = |r: &BattleRunner| r.missiles.iter().find(|(_, m)| m.is_live()).map(|(_, m)| m.fire_arrow);
    while live(&r).is_none() {
        r.step_one(man);
        assert!(r.fighters[man].delay > 5);
    }
    assert_eq!(live(&r), Some(0));
}

/// `BattleMan_StateCloseToAttack` (`0x00484BF9`, `:2000-2010`) steps first; the body refuses it, and he side-steps from his own cell
/// (`FUN_004904EC` `0x004904EC`), north-west first past the body. Hemmed in, he waits. No state 5 yet.
/// Ablations: `body_met_first` in `close_to_attack_tick`; `dir > 7` in `side_step_order`.
#[test]
fn an_archer_whose_target_is_gone_steps_away_from_a_body_beside_him() {
    for hemmed in [false, true] {
        let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Archers, 1)], &[(Troop::Pikemen, 1)]);
        let (man, body) = (of(&r, Troop::Archers), of(&r, Troop::Pikemen));
        place(&mut r, man, 20, 20);
        place(&mut r, body, 20, 19);
        kill(&mut r, body);
        for c in (19..=21).flat_map(|y| (19..=21).map(move |x| y * DIM + x)).filter(|&c| hemmed && c != 20 * DIM + 20) {
            r.field.cells[c].flags |= crate::terrain::flag::IMPASSABLE;
            r.sync_cell(c);
        }
        let sim = r.fighters[man].sim;
        (r.sim.figures[sim].state, r.sim.figures[sim].target) = (State::Shooting, None);
        r.step_one(man);
        let f = &r.fighters[man];
        assert_eq!((state(&r, man), f.delay), (State::Shooting, if hemmed { 100 } else { 0 }));
        assert_eq!((f.facing, f.progress.free), if hemmed { (f.facing, true) } else { (7, false) });
    }
}

/// `00480000.c:6475`: a pot beside a body answers 0, with no search and no wait. Ablation: the `Troop::Oil` arm of `held_by_body`.
#[test]
fn a_pot_beside_a_body_stands_without_a_wait() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Oil, 1)], &[(Troop::Pikemen, 1)]);
    let (pot, body) = (of(&r, Troop::Oil), of(&r, Troop::Pikemen));
    place(&mut r, pot, 20, 20);
    place(&mut r, body, 20, 19);
    r.fighters[pot].target = (30, 20);
    kill(&mut r, body);
    for _ in 0..50 {
        r.step_one(pot);
        assert_eq!((r.fighters[pot].x, r.fighters[pot].delay, r.fighters[pot].hold), (20, 0, 0));
    }
}

/// A save from when a wreck lay 120 ticks. Ablation: `corpse > CORPSE_FRAMES` for `owner == 0` in `state_dead`.
#[test]
fn a_wreck_past_eighty_ticks_in_an_older_save_is_cleared() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Catapults, 1)]);
    let engine = of(&r, Troop::Catapults);
    kill(&mut r, engine);
    r.fighters[engine].corpse = 100;
    r.step();
    assert_eq!(r.sim.figures[r.fighters[engine].sim].owner, 0);
}

/// `BattleMan_Step` (`:6501`): a step onto a body is refused, and it stays. Ablation: `occupant[dst] = None` in `enter`.
#[test]
fn a_man_who_walks_at_a_body_leaves_it_on_its_cell() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 1)]);
    let (man, body) = (of(&r, Troop::Swordsmen), of(&r, Troop::Pikemen));
    place(&mut r, man, 20, 20);
    place(&mut r, body, 21, 20);
    kill(&mut r, body);
    assert!(!r.enter(man, crate::pathfind::Pos::new(21, 20)));
    assert_eq!(r.occupant_of(21, 20), Some(body));
}

/// `[D]` ours writes each man's `target` on a clicked enemy; `BattleUnit_Order` (`0x00479E90`) does not. Ablation: the `filter` in `order_with`.
#[test]
fn men_ordered_onto_a_body_still_charge() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 1), (Troop::Peasants, 1)]);
    let (man, body, foe) = (of(&r, Troop::Swordsmen), of(&r, Troop::Pikemen), of(&r, Troop::Peasants));
    place(&mut r, man, 20, 20);
    place(&mut r, body, 20, 26);
    place(&mut r, foe, 20, 34);
    kill(&mut r, body);
    let unit = r.unit_of(man);
    r.order_full(unit, 20, 26, Some(body), false, Formation::Keep);
    r.charge_all(r.units.get(unit).owner);
    r.step_one(man);
    assert_eq!((state(&r, man), r.sim.figures[r.fighters[man].sim].target), (State::Chasing, Some(r.fighters[foe].sim)));
}
