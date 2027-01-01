//! State 5, `BattleMan_StateIdle` (`0x004832EA`), and who is put in it (#534); a charge's routes (#535).

use crate::ai::World;
use crate::figure::State;
use crate::runner::combat::tests_wall::state;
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

/// `0x004832EA` never reaches `BattleMan_Step`; the enemy's own step brings both in (`00480000.c:6476-6498`).
/// Ablations: `State::Idle => false` in `at_rest`; `just_ordered &= true` in `step_one`.
#[test]
fn an_idle_man_waits_for_the_enemy_beside_him_to_strike() {
    for troop in [Troop::Swordsmen, Troop::Archers] {
        let (mut r, man, foe) = idle(troop, Troop::Pikemen, (20, 21));
        r.fighters[man].just_ordered = true;
        for _ in 0..50 {
            r.step_one(man);
            assert_eq!(state(&r, man), State::Idle, "{troop:?}");
        }
        assert!(!r.fighters[man].just_ordered, "sent to his own cell he takes one step (`00480000.c:3920`, `:1357`, `:6420`)");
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

/// `[D]` ours: a man whose chase or digging ended between two cells ends that step, then stops, enemy beside him or not;
/// `BattleMan_StateIdle` (`0x004832EA`) never steps. Ablation: `idle = self.at_rest(i) && !landed` in `step_one`.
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

/// The unit of `man` under Modern controls.
fn modern(r: &mut BattleRunner, man: usize) -> usize {
    let unit = r.unit_of(man);
    r.units.get_mut(unit).human = true;
    r.modern.realms = 1 << r.units.get(unit).owner;
    unit
}

/// `[I]` ours, C373: a Modern man at rest strikes whom he touches, under Hold and Move too. Ablations: `touched` false;
/// `engages` for `is_modern`; `!standing &&` in `touched`; `&& !modern` out of `just_ordered`'s line.
#[test]
fn a_modern_man_at_rest_strikes_the_enemy_beside_him() {
    for (passive, was) in [(false, State::Idle), (true, State::Idle), (true, State::Standing)] {
        let (mut r, man, foe) = idle(Troop::Swordsmen, Troop::Pikemen, (20, 21));
        let unit = modern(&mut r, man);
        r.modern.modes[unit].passive = passive;
        r.fighters[man].just_ordered = true;
        let sim = r.fighters[man].sim;
        r.sim.figures[sim].state = was;
        r.step_one(man);
        r.step_one(man);
        assert_eq!((state(&r, man), state(&r, foe)), (State::Melee, State::Melee), "{passive} {was:?}");
    }
}

/// `[I]` ours, C373. Ablations: the `engines_only` arm of `engage`; `works` in `join_melee`.
#[test]
fn a_modern_engine_is_not_charged_off_its_work() {
    let (mut r, man, foe) = idle(Troop::BatteringRams, Troop::Pikemen, (23, 20));
    let (unit, sim) = (modern(&mut r, man), r.fighters[man].sim);
    r.sim.figures[sim].state = State::Battering;
    r.units.get_mut(unit).hit_memory = 5;
    r.units.get_mut(unit).last_attacker = r.unit_of(foe) as _;
    r.engage(unit);
    assert!(!r.units.get(unit).halted);
    r.join_melee(unit);
    assert_eq!(state(&r, man), State::Battering);
}

/// `[I]` ours, C373. Ablations: the restore after `charge_nearest`, and after
/// `shoot_at_unit`; `engines_only` out of `clear`; its arm below `missile`.
#[test]
fn a_modern_engine_among_men_keeps_its_work_and_goes_on_when_they_fall() {
    for troop in [Troop::Swordsmen, Troop::Archers] {
        engine_among(troop);
    }
}

fn engine_among(troop: Troop) {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::BatteringRams, 1), (troop, 1)], &[(Troop::Pikemen, 1)]);
    let (ram, man, foe) = (of(&r, Troop::BatteringRams), of(&r, troop), of(&r, Troop::Pikemen));
    place(&mut r, ram, 20, 20);
    place(&mut r, man, 22, 20);
    place(&mut r, foe, 22, 23);
    let unit = modern(&mut r, man);
    let (ram_sim, man_sim) = (r.fighters[ram].sim, r.fighters[man].sim);
    r.sim.figures[ram_sim].unit = unit as _;
    r.sim.figures[ram_sim].state = State::Battering;
    r.units.get_mut(unit).hit_memory = 5;
    r.units.get_mut(unit).last_attacker = r.unit_of(foe) as _;
    for (u, y) in [(unit, 20), (r.unit_of(foe), 23)] {
        (r.units.get_mut(u).x, r.units.get_mut(u).y) = (22, y);
    }
    let him = if troop == Troop::Archers { State::Shooting } else { State::Chasing };
    r.engage(unit);
    assert_eq!((state(&r, ram), state(&r, man), r.modern.modes[unit].engaged), (State::Battering, him, true));
    r.sim.figures[man_sim].men = 0;
    r.sim.figures[man_sim].owner = 0;
    r.sim.figures[man_sim].state = State::Idle;
    r.engage(unit);
    assert!(!r.modern.modes[unit].engaged && !r.units.get(unit).halted);
    r.sim.figures[ram_sim].state = State::Battering;
    r.units.get_mut(unit).target_x = 50;
    r.engage(unit);
    let now = (state(&r, ram), r.units.get(unit).target_x, r.modern.modes[unit].engaged);
    assert_eq!(now, (State::Battering, 50, false), "among {troop:?}: not sent again");
}

/// `[I]` ours, C373: a ram whose duel is over goes on to its attack-move point. Ablation: `engaged |= in_melee`.
#[test]
fn a_modern_engine_that_was_struck_goes_on_after_the_fight() {
    let (mut r, man, _) = idle(Troop::BatteringRams, Troop::Pikemen, (40, 20));
    let unit = modern(&mut r, man);
    r.modern.modes[unit].attack_move = Some((30, 20));
    r.units.get_mut(unit).in_melee = true;
    r.engage(unit);
    r.units.get_mut(unit).in_melee = false;
    r.engage(unit);
    assert_eq!((r.units.get(unit).target_x, r.units.get(unit).target_y), (30, 20));
    assert!(r.fighters[man].target.0 > 20, "the ram itself is sent");
}

/// `[I]` ours, C384: when soldiers merged with a ram finish a fight, the ram stays at its gate. Ablation: `reform_gate = ` in `engage`.
#[test]
fn a_ram_with_no_point_to_go_on_to_stays_at_its_gate_after_a_fight() {
    for (point, ram_after) in [(None, State::Battering), (Some((30, 20)), State::Idle)] {
        let mut r = BattleRunner::deploy(blank_field(), &[(Troop::BatteringRams, 1), (Troop::Swordsmen, 1)], &[(Troop::Pikemen, 1)]);
        let (ram, man) = (of(&r, Troop::BatteringRams), of(&r, Troop::Swordsmen));
        place(&mut r, ram, 20, 20);
        place(&mut r, man, 24, 20);
        let unit = modern(&mut r, man);
        let (ram_sim, man_sim) = (r.fighters[ram].sim, r.fighters[man].sim);
        r.sim.figures[ram_sim].unit = unit as _;
        r.sim.figures[ram_sim].owner_is_human = true;
        r.sim.figures[ram_sim].state = State::Battering;
        r.sim.figures[man_sim].state = State::Chasing;
        r.modern.modes[unit].engaged = true;
        r.modern.modes[unit].attack_move = point;
        r.engage(unit);
        assert!(!r.modern.modes[unit].engaged);
        assert_eq!((state(&r, ram), state(&r, man)), (ram_after, State::Idle), "{point:?}");
    }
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

/// `BattleMan_StateFillMoat` (`0x00483FE1`, `00480000.c:1730`): `state = 5`. Ablations: `State::Idle` in `aim_at_water`; `standing &&` out of `just_ordered`'s line in `step_one`.
#[test]
fn a_digger_with_no_ditch_left_stands_where_he_is() {
    let (mut r, man, _) = idle(Troop::Peasants, Troop::Pikemen, (60, 60));
    let sim = r.fighters[man].sim;
    r.sim.figures[sim].state = State::FillingMoat;
    r.fighters[man].target = (30, 20);
    r.fighters[man].just_ordered = true;
    for _ in 0..200 {
        r.step_one(man);
    }
    assert!(r.fighters[man].just_ordered, "no step clears `+0x18D` (`00480000.c:1730`)");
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

/// `BattleMan_StateIdle` (`0x004832EA`, `00480000.c:1417`) and `BattleMan_StateDelay` (`0x00482F91`, `:1305`): no bow pose at `weaponClass` 0 [V].
/// A peasant's sheet ends at 97; the north-west (facing 7) bow pose is 101. Ablation: `WEAPON_CLASS[..] == 0` in `fire_tick`.
#[test]
fn a_man_without_a_bow_never_stands_in_the_bow_pose() {
    for troop in crate::troop::ALL_TROOPS.into_iter().filter(|t| !t.is_siege()) {
        for delay in [0, 100] {
            let (mut r, man, foe) = idle(troop, Troop::Pikemen, (30, 20));
            let (sim, held) = (r.fighters[man].sim, r.fighters[foe].sim);
            r.sim.figures[sim].target = Some(held);
            r.fighters[man].delay = delay;
            r.step_one(man);
            let bow = WeaponClass::for_troop(troop).is_some();
            assert_eq!(r.fighters[man].anim == Motion::Shooting, bow, "{troop:?} delay {delay}");
        }
    }
}
