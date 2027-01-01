//! C463: a Modern besieger's order at a raised drawbridge. Each test names the line whose removal turns it red.

use super::modern_tests::*;
use super::*;
use crate::siege::{FLAG_DRAWBRIDGE, SURFACE_DRAWBRIDGE, SURFACE_GROUND};

/// A cliff along row 40, a raised bridge in it on x 38..=41 and open ground behind. Ours are besiegers at row 60, the enemy far behind the cliff.
fn gate(ours: &[(Troop, u16)]) -> BattleRunner {
    let mut r = duel(ours, &[(Troop::Pikemen, 1)]);
    r.siege.is_siege = true;
    r.siege.castle_level = 3;
    for x in 0..DIM {
        let c = &mut r.field.cells[40 * DIM + x];
        (c.flags, c.surface) = match x {
            38..=41 => (FLAG_DRAWBRIDGE, SURFACE_DRAWBRIDGE),
            _ => (terrain::flag::IMPASSABLE, SURFACE_GROUND),
        };
    }
    r.rebuild_blocked();
    let foe = unit_of_troop(&r, Troop::Pikemen);
    put(&mut r, foe, 70, 5);
    let mine: Vec<usize> = (1..=MAX_UNITS).filter(|&u| u != foe && r.units.get(u).is_live()).collect();
    for (k, &u) in mine.iter().enumerate() {
        put(&mut r, u, 34 + 6 * k as u8, 60);
        r.units.get_mut(u).side = SIDE_B;
        for m in r.members(u) {
            r.fighters[m].side = SIDE_B;
        }
    }
    r
}

fn all(r: &BattleRunner) -> Vec<usize> {
    (0..r.fighters.len()).filter(|&i| r.fighters[i].side == SIDE_B && r.is_alive(i)).collect()
}

fn send(r: &mut BattleRunner, at: (u8, u8)) {
    let men: Vec<u8> = all(r).into_iter().map(|m| m as u8).collect();
    assert!(r.command(ME, &men, Verb::Move, at, None, false).is_some());
}

fn cells(r: &BattleRunner, men: &[usize]) -> Vec<(u8, u8)> {
    men.iter().map(|&m| (r.fighters[m].x, r.fighters[m].y)).collect()
}

/// Ablate the `bridge_dests` call in `command` and the men change cells below the bridge for good; set `GATEHOUSE` to 0
/// and the click behind the bridge does; ablate `ox > east || ..` and they stand in front of it.
#[test]
fn men_sent_at_a_raised_drawbridge_stand_still_beside_it() {
    for at in [(38, 40), (41, 40), (39, 38)] {
        let mut r = gate(&[(Troop::Macemen, 6)]);
        send(&mut r, at);
        r.run(1200);
        let men = all(&r);
        let there = cells(&r, &men);
        assert!(there.iter().all(|&(x, y)| y > 40 && y < 46 && !(37..=42).contains(&x)), "{at:?}: {there:?}");
        for _ in 0..1200 {
            r.step();
            assert_eq!(cells(&r, &men), there, "{at:?}, frame {}", r.tick);
        }
    }
}

/// `A` and a click on a man at the gatehouse passes him (C459). Ablate `gone_at` for `target` in `command`.
#[test]
fn men_sent_with_attack_move_at_a_man_on_the_gatehouse_stop_beside_the_bridge() {
    let mut r = gate(&[(Troop::Macemen, 6)]);
    let foe = r.members(unit_of_troop(&r, Troop::Pikemen))[0];
    crate::runner::movement::place(&mut r, foe, 39, 38);
    r.settle();
    let men: Vec<u8> = all(&r).into_iter().map(|m| m as u8).collect();
    assert!(r.command(ME, &men, Verb::AttackMove, (39, 38), Some(foe), false).is_some());
    let (x, y) = r.unit_dest(unit_of_troop(&r, Troop::Macemen));
    assert!(y > 40 && !(37..=42).contains(&x), "({x}, {y})");
}

/// Ablate `+ apart(middle, ..)`: the men at the east end walk past the bridge to its west side.
#[test]
fn men_take_the_side_of_the_bridge_they_come_from() {
    for (x, east) in [(20, false), (55, true)] {
        let mut r = gate(&[(Troop::Macemen, 6)]);
        let unit = unit_of_troop(&r, Troop::Macemen);
        put(&mut r, unit, x, 45);
        send(&mut r, (39, 40));
        assert_eq!(r.unit_dest(unit).0 > 40, east, "{:?}", r.unit_dest(unit));
    }
}

/// Ablate `rams` in `reform_unit`: two rams get a slot each, the first gives up below the bridge and the gate takes no hit.
/// Ablate `FLAG_DRAWBRIDGE` in `is_castle`: the order is no attack on the castle.
#[test]
fn two_rams_sent_at_the_drawbridge_do_not_block_each_other() {
    let mut r = gate(&[(Troop::BatteringRams, 2)]);
    let unit = unit_of_troop(&r, Troop::BatteringRams);
    put(&mut r, unit, 36, 57);
    let second = r.members(unit)[1];
    crate::runner::movement::place(&mut r, second, 39, 57);
    send(&mut r, (40, 40));
    assert!(r.attacks_castle(unit));
    r.run(4000);
    assert!(r.siege.gate_breached, "{} hits", r.siege.gate_hits);
}

/// Ablate `filter(inner)` in `ram_cell`: a ram at the bridge's end meets the gatepost.
#[test]
fn rams_sent_with_their_army_break_the_drawbridge() {
    for at in [(38, 40), (40, 40), (41, 40), (39, 38)] {
        let mut r = gate(&[(Troop::BatteringRams, 2), (Troop::Macemen, 12)]);
        send(&mut r, at);
        r.run(4000);
        assert!(r.siege.gate_breached, "{at:?}: {} hits", r.siege.gate_hits);
    }
}

/// Ablate `walk[..] != 0` in `bridge_dests` and the men sent at the ground below the bridge go beside it; ablate `!water` and the diggers do.
#[test]
fn an_order_at_the_ground_or_the_moat_below_the_bridge_stays_as_it_is() {
    for moat in [false, true] {
        let mut r = gate(&[(Troop::Macemen, 6)]);
        let c = 43 * DIM + 39;
        if moat {
            (r.field.cells[c].flags, r.field.cells[c].surface) = (terrain::flag::IMPASSABLE, crate::siege::SURFACE_WATER);
            r.sync_cell(c);
        }
        send(&mut r, (39, 43));
        assert_eq!(r.unit_dest(unit_of_troop(&r, Troop::Macemen)), (39, 43), "moat {moat}");
        r.run(60);
        let digs = all(&r).iter().any(|&m| r.sim.figures[r.fighters[m].sim].state == State::FillingMoat);
        assert_eq!(digs, moat);
    }
}

fn units_of(r: &BattleRunner, troop: Troop) -> Vec<usize> {
    (1..=MAX_UNITS).filter(|&u| r.members(u).first().is_some_and(|&m| r.fighters[m].troop == troop)).collect()
}

/// Ablate `!taken[..]` in `beside_bridge`: the units share one cell, their block grows over the bridge's columns and the ram is shut out.
/// Ablate `take_ordered_places` and that happens to orders given while paused.
#[test]
fn units_sent_one_after_another_leave_the_ram_its_way() {
    for between in [0, 600] {
        let mut r = gate(&[(Troop::BatteringRams, 1), (Troop::Macemen, 24)]);
        let (units, rams) = (units_of(&r, Troop::Macemen), units_of(&r, Troop::BatteringRams));
        assert!(units.len() > 2);
        let spots = (0..).map(|k| (10 + 10 * k, 60)).take(rams.len()).chain((0..).map(|k| (50 + 5 * k, 50)));
        for (&u, (x, y)) in rams.iter().chain(&units).zip(spots) {
            put(&mut r, u, x, y);
            // An idle unit walks back to its destination.
            (r.units.get_mut(u).target_x, r.units.get_mut(u).target_y) = (x.into(), y.into());
        }
        for &u in &units {
            assert!(r.command(ME, &men(&r, &[u]), Verb::Move, (39, 40), None, false).is_some());
            r.run(between);
        }
        r.run(2000);
        let there = cells(&r, &units.iter().flat_map(|&u| r.members(u)).collect::<Vec<_>>());
        assert!(there.iter().all(|&(x, y)| y < 50 && !(37..=42).contains(&x)), "{between}: {there:?}");
        assert!(r.command(ME, &men(&r, &rams), Verb::Move, (40, 40), None, false).is_some());
        r.run(3000);
        assert!(r.siege.gate_breached, "{between}: {} hits", r.siege.gate_hits);
    }
}
