//! What a charge, a joined fight and Charge All leave a man (#581); a Modern unit's men at an engine (#565).

use crate::ai::World;
use crate::figure::State;
use crate::runner::modern_engine_tests::at_a_ram_with;
use crate::runner::movement::{of, place};
use crate::runner::*;
use crate::Troop;

/// A man on a route with a far enemy as his target, a nearer enemy, and his unit; `human` a Modern unit.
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
    (r, man, unit, him)
}

/// `Order_ChargeNearest` (`0x0048C8AF`, `00480000.c:5110-5112`). Ablations: `if modern` as `true`, then `false`, in `charge_nearest`.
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

/// `Battle_ChargeAll` (`0x0047A76D`, `00470000.c:4471-4476`). Ablation: `drop_route()` in `charge_all`.
#[test]
fn charge_all_leaves_each_man_his_enemy_and_his_route() {
    let (mut r, man, unit, far) = on_a_route(false);
    r.charge_all(r.units.get(unit).owner);
    let (f, me) = (&r.fighters[man], r.sim.figures[r.fighters[man].sim]);
    assert_eq!((me.state, me.target, f.path.len(), f.barred), (State::Chasing, Some(far), 2, 3));
}

/// One man attacks a ram whose guard has fallen; the rest of his unit is idle.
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

/// `[I]` ours, C376: the 500-frame reform; the player's own order takes him off. Ablations: `stay` as `false`, then `true`, in `step`.
#[test]
fn a_reform_leaves_a_man_attacking_a_ram_and_the_players_order_does_not() {
    for ordered in [false, true] {
        let (mut r, man, unit) = one_at_a_ram();
        r.modern.realms = 1 << r.units.get(unit).owner;
        r.modern.modes[unit].passive = true;
        r.units.get_mut(unit).reform = 1;
        r.units.get_mut(unit).reform_gate = ordered;
        for _ in 0..FIRST_THINK {
            r.step();
            if r.units.get(unit).reform > 1 {
                break;
            }
        }
        assert!(r.units.get(unit).reform > 1, "reformed");
        assert_eq!(r.sim.figures[r.fighters[man].sim].state == State::Melee, !ordered, "ordered {ordered}");
    }
}
const FIRST_THINK: u32 = 200;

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
