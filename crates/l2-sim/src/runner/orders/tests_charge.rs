//! What a charge, a joined fight and Charge All leave a man (#581); a Modern unit's men at an engine (#565).

use crate::ai::World;
use crate::figure::State;
use crate::runner::modern_engine_tests::at_a_ram_with;
use crate::runner::movement::{of, place};
use crate::runner::*;
use crate::Troop;

fn on_a_route(human: bool) -> (BattleRunner, usize, usize, usize) {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 1), (Troop::Macemen, 1)]);
    let (man, near, far) = (of(&r, Troop::Swordsmen), of(&r, Troop::Pikemen), of(&r, Troop::Macemen));
    place(&mut r, man, 20, 20);
    place(&mut r, near, 20, 30);
    place(&mut r, far, 20, 50);
    let unit = r.unit_of(man);
    r.units.get_mut(unit).human = human;
    r.modern.realms = if human { 1 << r.units.get(unit).owner } else { 0 };
    let (me, him) = (r.fighters[man].sim, r.fighters[far].sim);
    r.sim.figures[me].target = Some(him);
    r.fighters[man].path = vec![Pos::new(40, 5), Pos::new(30, 5)];
    r.fighters[man].barred = 3;
    r.fighters[man].delay = 100;
    (r, man, unit, him)
}

/// `Order_ChargeNearest` (`0x0048C8AF`, `00480000.c:5110-5112`). Ablations: `if modern` as `true`, then `false`, in
/// `charge_nearest`; `delay = 0` in `drop_charged_routes`.
#[test]
fn a_computer_charge_leaves_each_man_his_enemy() {
    for human in [false, true] {
        let (mut r, man, unit, far) = on_a_route(human);
        let mut w = World {
            units: &mut r.units,
            figures: &mut r.sim.figures,
            positions: &r.positions,
            field: &r.ai_field,
            ai: &mut r.ai,
        };
        w.charge_nearest(unit);
        r.drop_charged_routes();
        assert_eq!(r.fighters[man].delay, 0);
        let me = r.sim.figures[r.fighters[man].sim];
        assert_eq!((me.state, me.target), (State::Chasing, (!human).then_some(far)), "human {human}");
    }
}

/// `BattleUnit_JoinMelee` (`0x0048F079`, `00480000.c:6341-6352`). Ablations: `if u.human` as `true`, then `false`, in `join_melee`.
#[test]
fn a_joined_fight_leaves_each_man_his_enemy_and_his_route() {
    for human in [false, true] {
        let (mut r, man, unit, far) = on_a_route(human);
        r.join_melee(unit);
        let (f, me) = (&r.fighters[man], r.sim.figures[r.fighters[man].sim]);
        let kept = (State::Chasing, Some(far), 2, 3);
        assert_eq!((me.state, me.target, f.path.len(), f.barred), if human { (State::Chasing, None, 0, 0) } else { kept }, "human {human}");
    }
}

/// `Battle_ChargeAll` (`0x0047A76D`, `00470000.c:4471-4476`). Ablations: `drop_route()` in `charge_all`; `delay = 0` out of it.
#[test]
fn charge_all_leaves_each_man_his_enemy_and_his_route() {
    let (mut r, man, unit, far) = on_a_route(false);
    r.charge_all(r.units.get(unit).owner);
    let (f, me) = (&r.fighters[man], r.sim.figures[r.fighters[man].sim]);
    assert_eq!((me.state, me.target, f.path.len(), f.barred, f.delay), (State::Chasing, Some(far), 2, 3, 0));
}

fn one_at_a_ram() -> (BattleRunner, usize, usize) {
    let (mut r, units, ram) = at_a_ram_with(1, 16);
    let man = r.members(units[0])[0];
    let (a, b) = (r.fighters[man].sim, r.fighters[ram].sim);
    let (x, y) = (r.fighters[ram].x, r.fighters[ram].y);
    place(&mut r, man, x, y + 3);
    r.sim.engage(a, b);
    (r, man, units[0])
}

/// `[I]` ours, C376: the order after a charge. Ablation: `carry_on` out of `engage`.
#[test]
fn a_man_attacking_a_ram_goes_on_when_his_units_charge_ends() {
    let (mut r, man, unit) = one_at_a_ram();
    r.modern.modes[unit].engaged = true;
    r.modern.modes[unit].attack_move = Some((40, 40));
    r.units.get_mut(unit).halted = true;
    r.engage(unit);
    assert!(!r.modern.modes[unit].engaged, "the charge is over");
    assert_eq!(r.sim.figures[r.fighters[man].sim].state, State::Melee);
    let sent = r.members(unit).into_iter().filter(|&m| r.sim.figures[r.fighters[m].sim].state == State::Idle).count();
    assert_eq!(sent, r.members(unit).len() - 1, "the rest are sent on");
}

/// `[I]` ours, C376: the 500-frame reform; the player's own order takes him off. Ablations, in `step`: `stay` as
/// `false`; `!reform_gate` out; `is_modern` out.
#[test]
fn a_reform_leaves_a_man_attacking_a_ram_and_the_players_order_does_not() {
    for (ordered, modern) in [(false, true), (true, true), (false, false)] {
        let (mut r, man, unit) = one_at_a_ram();
        r.modern.realms = if modern { 1 << r.units.get(unit).owner } else { 0 };
        r.modern.modes[unit].passive = true;
        r.units.get_mut(unit).reform = 1;
        r.units.get_mut(unit).reform_gate = ordered;
        for _ in 0..crate::ai::THINK_INTERVAL {
            r.step();
            if r.units.get(unit).reform > 1 {
                break;
            }
        }
        assert!(r.units.get(unit).reform > 1, "reformed");
        assert_eq!(r.sim.figures[r.fighters[man].sim].state == State::Melee, modern && !ordered, "ordered {ordered}, modern {modern}");
    }
}

/// `[I]` ours, C376: `nearest_enemy_unit` counts engines, and `chase_target` picks none. Ablation: the `manned` test in `engage`.
#[test]
fn a_unit_of_engines_alone_is_not_charged_at() {
    for manned in [false, true] {
        let (mut r, units, ram) = at_a_ram_with(1, 16);
        let (mine, his) = (units[0], r.unit_of(ram));
        r.modern.realms = 1 << r.units.get(mine).owner;
        r.units.get_mut(his).figures = 3;
        let (x, y) = (r.units.get(mine).x, r.units.get(mine).y);
        (r.units.get_mut(his).x, r.units.get_mut(his).y) = (x, y - 5);
        if manned {
            let foot = r.fighters[of(&r, Troop::Peasants)].sim;
            r.sim.figures[foot].unit = his as u16;
        }
        r.engage(mine);
        assert_eq!(r.modern.modes[mine].engaged, manned);
    }
}

/// `[I]` ours, C376: a first charge does take him off the ram. Ablation: `u.halted ||` as `true ||` in `engage`.
#[test]
fn a_first_charge_takes_a_man_off_the_ram() {
    let (mut r, man, unit) = one_at_a_ram();
    let guard = r.unit_of(of(&r, Troop::Peasants));
    let (x, y) = (r.units.get(unit).x, r.units.get(unit).y);
    r.units.get_mut(guard).figures = 3;
    (r.units.get_mut(guard).x, r.units.get_mut(guard).y) = (x, y + 5);
    r.engage(unit);
    assert_eq!(r.sim.figures[r.fighters[man].sim].state, State::Chasing);
}

/// `[I]` ours, C376: the bows of his unit shoot, he keeps attacking the ram; bows also shoot at a unit of engines alone. Ablations: `carry_on`
/// after `shoot_at_unit`; `missile ||` out of the `nearest_enemy_unit_of` closure.
#[test]
fn a_bowman_attacking_a_ram_goes_on_while_the_others_shoot() {
    for foot in [0, 16] {
        let (mut r, units, ram) = at_a_ram_with(1, foot);
        let (unit, his) = (units[0], r.unit_of(ram));
        let men = r.members(unit);
        for &m in &men {
            r.fighters[m].troop = Troop::Archers;
            r.sim.figures[r.fighters[m].sim].troop = Troop::Archers;
        }
        r.units.get_mut(unit).category = 1;
        let (x, y) = (r.units.get(unit).x, r.units.get(unit).y);
        (r.units.get_mut(his).x, r.units.get_mut(his).y) = (x, y - 5);
        let (a, b) = (r.fighters[men[0]].sim, r.fighters[ram].sim);
        r.sim.engage(a, b);
        r.sync_positions();
        r.engage(unit);
        assert!(r.modern.modes[unit].engaged, "{foot} foot");
        assert_eq!(r.sim.figures[a].state, State::Melee, "{foot} foot");
        assert_eq!(r.sim.figures[r.fighters[men[1]].sim].state, State::Shooting, "{foot} foot");
    }
}
