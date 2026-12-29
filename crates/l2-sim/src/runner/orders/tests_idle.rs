//! State 5, `BattleMan_StateIdle` (`0x004832EA`), and who is put in it (#534); a charge's routes (#535).

use crate::ai::World;
use crate::figure::State;
use crate::runner::movement::{of, place};
use crate::runner::*;
use crate::{Troop, WeaponClass};

/// A man at (20, 20), on his target, and an enemy at `foe`.
fn idle(troop: Troop, enemy: Troop, foe: (u8, u8)) -> (BattleRunner, usize, usize) {
    let mut r = BattleRunner::deploy(blank_field(), &[(troop, 1)], &[(enemy, 1)]);
    let (man, other) = (of(&r, troop), of(&r, enemy));
    place(&mut r, man, 20, 20);
    place(&mut r, other, foe.0, foe.1);
    for i in [man, other] {
        r.fighters[i].target = (r.fighters[i].x, r.fighters[i].y);
    }
    (r, man, other)
}

fn state(r: &BattleRunner, i: usize) -> State {
    r.sim.figures[r.fighters[i].sim].state
}

/// `0x004832EA` never reaches `BattleMan_Step`; the enemy's own step brings both in (`00480000.c:6476-6498`).
/// Ablations: `State::Idle => false` in `at_rest`; `just_ordered = false` for an idle man in `step_one`.
#[test]
fn an_idle_man_waits_for_the_enemy_beside_him_to_strike() {
    for troop in [Troop::Swordsmen, Troop::Archers] {
        let (mut r, man, foe) = idle(troop, Troop::Pikemen, (20, 21));
        r.fighters[man].just_ordered = true;
        for _ in 0..50 {
            r.step_one(man);
            assert_eq!(state(&r, man), State::Idle, "{troop:?}");
        }
        assert!(r.fighters[man].just_ordered, "only `BattleMan_Step` clears `+0x18D` (`00480000.c:6419`)");
        r.fighters[foe].target = (20, 10);
        r.step_one(foe);
        assert_eq!((state(&r, man), state(&r, foe)), (State::Melee, State::Melee), "{troop:?}");
    }
}

/// `BattleMan_StateWalk` (`0x0048314E`) looks on the frame he lands (`00480000.c:6416`). Ablation: `&& !landed` in `step_one`.
#[test]
fn a_man_who_has_just_arrived_turns_on_an_enemy_beside_him() {
    let (mut r, man, _) = idle(Troop::Swordsmen, Troop::Pikemen, (22, 21));
    r.fighters[man].target = (21, 20);
    for _ in 0..200 {
        r.step_one(man);
    }
    assert_eq!((r.fighters[man].x, state(&r, man)), (21, State::Melee));
}

/// `BattleMan_StateIdle` (`0x004832EA`): a man whose chase or digging ended between two cells ends that step and stops,
/// enemy beside him or not. Ablation: `idle = self.at_rest(i) && !landed` in `step_one`.
#[test]
fn a_man_who_stands_down_between_two_cells_ends_that_step_only() {
    let (mut r, man, _) = idle(Troop::Swordsmen, Troop::Pikemen, (22, 21));
    r.fighters[man].target = (30, 20);
    r.step_one(man);
    assert!(!r.fighters[man].progress.free);
    let sim = r.fighters[man].sim;
    r.sim.figures[sim].state = State::Standing;
    for _ in 0..200 {
        r.step_one(man);
    }
    assert_eq!((r.fighters[man].x, state(&r, man)), (21, State::Standing));
}

/// `[I]` ours, C373: a Modern man left idle engages when touched, on Hold too. Ablation: `!self.is_modern` in `step_one`.
#[test]
fn a_modern_man_left_idle_strikes_the_enemy_beside_him() {
    let (mut r, man, foe) = idle(Troop::Swordsmen, Troop::Pikemen, (20, 21));
    let unit = r.unit_of(man);
    r.units.get_mut(unit).human = true;
    r.modern.realms = 1 << r.units.get(unit).owner;
    r.step_one(man);
    r.step_one(man);
    assert_eq!((state(&r, man), state(&r, foe)), (State::Melee, State::Melee));
}

/// `[I]` ours, C373. Ablation: the `is_siege` test in `engage`.
#[test]
fn a_modern_engine_is_not_charged_off_its_work() {
    let (mut r, man, _) = idle(Troop::BatteringRams, Troop::Pikemen, (23, 20));
    let (unit, sim) = (r.unit_of(man), r.fighters[man].sim);
    r.sim.figures[sim].state = State::Battering;
    r.units.get_mut(unit).hit_memory = 5;
    r.units.get_mut(unit).last_attacker = r.unit_of(r.fighters.len() - 1) as _;
    r.engage(unit);
    assert_eq!(state(&r, man), State::Battering);
}

/// `BattleMan_FireMissile` (`0x00483337`, `00480000.c:1444`). Ablation: the `is_siege` test in `fire_tick`.
#[test]
fn an_idle_catapult_does_not_shoot() {
    let (mut r, man, _) = idle(Troop::Catapults, Troop::Pikemen, (30, 20));
    for _ in 0..1_000 {
        r.step_one(man);
    }
    assert_eq!(r.sim.cues.loosed(WeaponClass::Catapult), 0);
}

/// `BattleMan_StateFillMoat` (`0x00483FE1`, `00480000.c:1730`): `state = 5`. Ablation: `State::Idle` in `aim_at_water`.
#[test]
fn a_digger_with_no_ditch_left_stands_where_he_is() {
    let (mut r, man, _) = idle(Troop::Peasants, Troop::Pikemen, (60, 60));
    let sim = r.fighters[man].sim;
    r.sim.figures[sim].state = State::FillingMoat;
    r.fighters[man].target = (30, 20);
    for _ in 0..200 {
        r.step_one(man);
    }
    let f = &r.fighters[man];
    assert_eq!((state(&r, man), (f.x, f.y), f.target), (State::Standing, (20, 20), (30, 20)));
}

/// `Order_ChargeNearest` (`0x0048C8AF`, `00480000.c:5111-5112`). Ablations: `charged.push` in `charge_nearest`; the
/// `drop_charged_routes` call in `step`.
#[test]
fn a_computer_charge_takes_its_men_off_their_routes() {
    let (mut r, man, _) = idle(Troop::Swordsmen, Troop::Pikemen, (20, 30));
    r.fighters[man].path = vec![Pos::new(40, 5), Pos::new(30, 5)];
    r.fighters[man].barred = 3;
    let unit = r.unit_of(man);
    let mut w = World {
        units: &mut r.units,
        figures: &mut r.sim.figures,
        positions: &r.positions,
        field: &r.ai_field,
        ai: &mut r.ai,
    };
    w.charge_nearest(unit);
    r.step();
    assert!(r.fighters[man].path.is_empty());
    assert_eq!((r.fighters[man].barred, r.fighters[man].target), (0, (20, 30)));
    assert!(r.ai.charged.is_empty());
}

/// `Missile_Step` (`0x00492C8B`, `00490000.c:1320-1338`): a counted hit clears `engaged` and its debris never sets it, so
/// the catapult goes on; four high it withdraws. Ablations: `engaged = high`, then `range_ticks += 1000`, in `strike_wall_with_shot`.
#[test]
fn a_computer_catapult_stays_while_its_shots_count() {
    for (height, stays) in [(2, true), (4, false)] {
        let (mut r, man, _) = idle(Troop::Catapults, Troop::Pikemen, (60, 60));
        let sim = r.fighters[man].sim;
        r.sim.figures[sim].owner_is_human = false;
        for y in 19..=21usize {
            let c = &mut r.field.cells[y * DIM + 32];
            (c.elevation, c.surface, c.terrain) = (height, crate::siege::SURFACE_RAMPART_WALK, 0);
        }
        r.bombard(man, (32, 20));
        r.sim.figures[sim].reload_counter = 99;
        let mut withdrew = false;
        for _ in 0..600 {
            r.update_missiles();
            r.engine_fire_tick(man);
            withdrew |= r.units.get(r.unit_of(man)).orders == 0x1b;
        }
        assert_eq!(!withdrew, stays, "{height} high; {:?}", r.sim.cues);
    }
}
