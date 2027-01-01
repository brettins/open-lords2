//! C437: the places one order gives several units under Modern controls. `[I]` ours. Each test names the line whose removal
//! turns it red.

use super::modern_block_tests::*;
use super::modern_tests::*;
use super::*;

/// Ablate the `middle` answer of `place_kept`: each unit turns round its own.
#[test]
fn line_and_column_turn_the_selection_as_one_block() {
    let mut r = duel(&[(Troop::Archers, 24)], &[(Troop::Peasants, 1)]);
    let mine = units_of(&r, ME);
    send(&mut r, &mine, (40, 40));
    r.run(900);
    for (verb, wide) in [(Verb::Column, false), (Verb::Line, true)] {
        r.command(ME, &men(&r, &mine), verb, (0, 0), None, false);
        r.run(crate::unit::REFORM_ON_ORDER as u32 + 1);
        let at = where_sent(&r, &mine);
        let span = |v: Vec<u8>| v.iter().max().unwrap() - v.iter().min().unwrap() + 1;
        let (w, h) = (span(at.iter().map(|c| c.0).collect()), span(at.iter().map(|c| c.1).collect()));
        assert_eq!((w, h), if wide { (7, 4) } else { (4, 6) }, "{verb:?}");
    }
}

/// Ablate the engines' rows in `group_dests`: they stand in the block.
#[test]
fn siege_engines_line_up_behind_the_men() {
    let army = [(Troop::Archers, 24), (Troop::Catapults, 3), (Troop::BatteringRams, 2)];
    let mut r = duel(&army, &[(Troop::Peasants, 1)]);
    let mine = units_of(&r, ME);
    send(&mut r, &mine, (25, 20));
    let (engines, foot): (Vec<usize>, Vec<usize>) = mine.iter().partition(|&&u| !r.is_foot(u));
    assert!(engines.len() > 1 && foot.len() > 1);
    let (at, places) = (where_sent(&r, &foot), where_sent(&r, &engines));
    for (k, e) in places.iter().enumerate() {
        assert!(at.iter().all(|c| c.0.abs_diff(e.0) > 1 || c.1.abs_diff(e.1) > 1), "a man under the engine at {e:?}");
        assert!(places[..k].iter().all(|o| o.0.abs_diff(e.0) > 2 || o.1.abs_diff(e.1) > 2), "{places:?}");
    }
}

/// Ablate the `at_rest` arm of `place_kept`, or `unit_dest(unit)` in `units_of_men`: each unit, or the five told alone, form
/// up round its own middle.
#[test]
fn stop_and_hold_leave_a_block_as_it_stands() {
    let mut r = duel(&[(Troop::Archers, 36)], &[(Troop::Peasants, 1)]);
    let mine = units_of(&r, ME);
    send(&mut r, &mine, (40, 40));
    r.run(1000);
    let block = rect(36..45, 39..43);
    assert_eq!(stand(&r, &mine), block);
    let five: Vec<u8> = r.members(mine[1])[3..8].iter().map(|&m| m as u8).collect();
    for (verb, who) in [(Verb::Stop, men(&r, &mine)), (Verb::Hold, men(&r, &mine[..1])), (Verb::Stop, five)] {
        r.command(ME, &who, verb, (0, 0), None, false);
        r.run(600);
        assert_eq!(stand(&r, &units_of(&r, ME)), block, "{verb:?} to {}", who.len());
    }
}

/// Ablate the `slots` test in `holds_its_place` (answer `false`): the one unit told twice leaves the block.
#[test]
fn stop_and_then_hold_at_once_leave_a_unit_in_its_block() {
    let mut r = duel(&[(Troop::Archers, 36)], &[(Troop::Peasants, 1)]);
    let mine = units_of(&r, ME);
    send(&mut r, &mine, (40, 40));
    r.run(1000);
    let block = stand(&r, &mine);
    for verb in [Verb::Stop, Verb::Hold] {
        r.command(ME, &men(&r, &mine[..1]), verb, (0, 0), None, false);
        r.run(1);
    }
    r.run(600);
    assert_eq!(stand(&r, &mine), block);
}

/// Ablate `men.into_iter()` in `holds_its_place` for the men of `unit`: one unit's places lie in the new block too, so it goes on alone.
#[test]
fn stop_right_after_a_short_move_does_not_split_the_block() {
    for rows in 1..=4 {
        let mut r = duel(&[(Troop::Archers, 36), (Troop::Swordsmen, 4)], &[(Troop::Peasants, 1)]);
        let mine = units_of(&r, ME);
        // Four men in the last row, which the new block covers too.
        let last = unit_of_troop(&r, Troop::Swordsmen);
        put(&mut r, last, 40, 60);
        send(&mut r, &mine, (40, 40));
        r.run(1000);
        r.command(ME, &men(&r, &mine), Verb::Move, (40, 40 + rows), None, false);
        r.run(1);
        r.command(ME, &men(&r, &mine), Verb::Stop, (0, 0), None, false);
        assert!(mine.iter().all(|&u| r.unit_dest(u) == r.unit_dest(mine[0])), "{rows}");
    }
}

/// Ablate `holds_its_place` in `place_kept`: the men still rest at the old place, and the block marches to the click.
#[test]
fn stop_right_after_a_move_keeps_the_block_from_leaving() {
    let mut r = duel(&[(Troop::Archers, 36)], &[(Troop::Peasants, 1)]);
    let mine = units_of(&r, ME);
    send(&mut r, &mine, (40, 40));
    r.run(1000);
    r.command(ME, &men(&r, &mine), Verb::Move, (60, 60), None, false);
    r.run(1);
    r.command(ME, &men(&r, &mine), Verb::Stop, (0, 0), None, false);
    r.run(1000);
    let near = |&(x, y): &(u8, u8)| (35..=46).contains(&x) && (38..=44).contains(&y);
    assert!(stand(&r, &mine).iter().all(near), "{:?}", stand(&r, &mine));
}

/// Ablate the `own` place in `engage`'s release: each unit forms up round its own middle.
#[test]
fn a_block_that_leaves_to_fight_comes_back_to_its_place() {
    let mut r = duel(&[(Troop::Swordsmen, 24)], &[(Troop::Peasants, 4)]);
    let (mine, foe) = (units_of(&r, ME), units_of(&r, FOE)[0]);
    send(&mut r, &mine, (40, 40));
    r.run(1000);
    let block = stand(&r, &mine);
    r.command(ME, &men(&r, &mine), Verb::Stop, (0, 0), None, false);
    put(&mut r, foe, 40, 33);
    r.run(30);
    assert!(mine.iter().any(|&u| r.modern.mode(u).engaged));
    for m in r.members(foe) {
        r.sim.figures[r.fighters[m].sim].owner = 0;
    }
    r.run(600);
    assert_eq!(stand(&r, &mine), block);
}

/// Ablate `usable`: Line sends both units into the water between them. Ablate `GATHER`: units far apart walk together.
#[test]
fn line_does_not_send_units_into_water_or_across_the_field() {
    for (gap, water) in [(6, true), (30, false)] {
        let mut r = duel(&[(Troop::Archers, 24)], &[(Troop::Peasants, 1)]);
        let mine = units_of(&r, ME);
        put(&mut r, mine[0], 40, 40 - gap);
        put(&mut r, mine[1], 40, 40 + gap);
        if water {
            for c in (38 * DIM)..(43 * DIM) {
                r.field.cells[c].surface = crate::siege::SURFACE_WATER;
            }
        }
        r.command(ME, &men(&r, &mine), Verb::Line, (0, 0), None, false);
        for (&u, y) in mine.iter().zip([40 - gap, 40 + gap]) {
            assert!((r.units.get(u).target_y - y as i16).abs() < 4, "gap {gap}");
        }
    }
}

/// Ablate the `above` and `below` tests in `group_dests`: the rows fall on the map's last row, on each other.
#[test]
fn engines_line_up_in_front_when_there_is_no_room_behind() {
    let army = [(Troop::Archers, 24), (Troop::Catapults, 3), (Troop::BatteringRams, 2)];
    let mut r = duel(&army, &[(Troop::Peasants, 1)]);
    let mine = units_of(&r, ME);
    for &u in &mine {
        r.units.get_mut(u).y = 79;
    }
    let engines: Vec<usize> = (0..mine.len()).filter(|&k| !r.is_foot(mine[k])).collect();
    let dests = r.group_dests(&mine, (40, 75), None);
    assert!(engines.iter().all(|&k| dests[k].1 < 73), "{dests:?}");
    assert!(engines.iter().enumerate().all(|(n, &k)| engines[..n].iter().all(|&j| dests[j] != dests[k])), "{dests:?}");
}

/// Ablate `with.contains(&u)` in `place_kept`: units, or blocks, on their way to different places walk together.
#[test]
fn stop_and_hold_leave_units_that_were_sent_apart_where_they_are() {
    for (verb, archers, each) in [(Verb::Stop, 24, 1), (Verb::Hold, 24, 1), (Verb::Stop, 48, 2), (Verb::Hold, 48, 2)] {
        let mut r = duel(&[(Troop::Archers, archers)], &[(Troop::Peasants, 1)]);
        let mine = units_of(&r, ME);
        assert_eq!(mine.len(), 2 * each);
        for (group, y) in mine.chunks(each).zip([35, 45]) {
            for (&u, x) in group.iter().zip([32, 38]) {
                put(&mut r, u, x, y);
            }
            r.command(ME, &men(&r, group), Verb::Move, (60, y), None, false);
        }
        r.run(100);
        r.command(ME, &men(&r, &mine), verb, (0, 0), None, false);
        let apart = r.units.get(mine[each]).target_y - r.units.get(mine[0]).target_y;
        assert!(apart > 7, "{verb:?}, {each} units each: {apart} rows apart");
    }
}

/// Ablate `target.is_some() ||` in `group_dests`: the catapults line up behind the men.
#[test]
fn an_enemy_pointed_at_is_everyones_place() {
    let r = duel(&[(Troop::Archers, 24), (Troop::Catapults, 2)], &[(Troop::Peasants, 1)]);
    let mine = units_of(&r, ME);
    let foe = r.members(units_of(&r, FOE)[0])[0];
    assert!(r.group_dests(&mine, (40, 20), Some(foe)).iter().all(|&d| d == (40, 20)));
    assert!(r.group_dests(&mine, (40, 20), None).iter().any(|&d| d != (40, 20)));
}

/// Ablate `charge_is_over` in `holds_its_place`, either place: the block walks back to where it charged from. Ablate `State::Chasing` or
/// `State::Melee` in `place_kept`: the unit still fighting stops apart.
#[test]
fn stop_after_a_charge_keeps_the_units_where_they_fought() {
    for (verb, first) in [(Verb::Stop, State::Standing), (Verb::Hold, State::Standing), (Verb::Stop, State::Chasing), (Verb::Stop, State::Melee)] {
        let mut r = duel(&[(Troop::Swordsmen, 24)], &[(Troop::Peasants, 1)]);
        let (mine, foe) = (units_of(&r, ME), units_of(&r, FOE)[0]);
        put(&mut r, foe, 5, 5);
        send(&mut r, &mine, (40, 40));
        r.run(1000);
        r.charge_all(ME);
        for (k, &u) in mine.iter().enumerate() {
            let old: Vec<(u8, u8)> = r.members(u).into_iter().map(|m| r.fighters[m].target).collect();
            put(&mut r, u, 62, 58 + 3 * k as u8);
            let state = if k == 0 { first } else { State::Standing };
            for (m, target) in r.members(u).into_iter().zip(old) {
                r.fighters[m].target = target;
                r.sim.figures[r.fighters[m].sim].state = state;
            }
        }
        r.command(ME, &men(&r, &mine), verb, (0, 0), None, false);
        for &u in &mine {
            let d = r.unit_dest(u);
            assert!(chebyshev(d.0, d.1, 64, 61) <= 5, "{verb:?} {d:?}");
            assert_eq!(d, r.unit_dest(mine[0]), "{verb:?}: one block");
        }
    }
}

/// Ablate `went(u) == went(unit)` in `place_kept`: the unit that charged walks half the way back.
#[test]
fn stop_leaves_a_unit_that_charged_alone_where_it_fought() {
    let mut r = duel(&[(Troop::Swordsmen, 24)], &[(Troop::Peasants, 1)]);
    let (mine, foe) = (units_of(&r, ME), units_of(&r, FOE)[0]);
    put(&mut r, foe, 5, 5);
    send(&mut r, &mine, (40, 40));
    r.run(1000);
    put(&mut r, mine[0], 50, 40);
    for m in r.members(mine[0]) {
        r.sim.figures[r.fighters[m].sim].state = State::Standing;
    }
    let u = *r.units.get(mine[0]);
    r.command(ME, &men(&r, &mine), Verb::Stop, (0, 0), None, false);
    assert_eq!(r.unit_dest(mine[0]), (u.x, u.y));
    assert!(mine[1..].iter().all(|&u| r.unit_dest(u) == (40, 40)));
}
