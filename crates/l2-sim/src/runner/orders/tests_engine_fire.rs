//! `BattleMan_StateEngineFire` (`0x004843BC`) and the aim point `Formation_SendFigure` hands it. (#378)

use crate::figure::State;
use crate::runner::*;
use crate::{Troop, WeaponClass};
use l2_net::{Canonical, Decode, Encode, Reader};

fn catapult() -> (BattleRunner, usize, usize) {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Catapults, 1)]);
    let me = (0..r.fighters.len()).find(|&i| r.fighters[i].troop == Troop::Catapults).unwrap();
    let sim = r.fighters[me].sim;
    r.sim.figures[sim].state = State::EngineFire;
    r.sim.figures[sim].owner_is_human = false;
    let unit = r.unit_of(me);
    let (x, y) = (r.fighters[me].x, r.fighters[me].y);
    r.fighters[me].target = (x, y);
    r.units.get_mut(unit).aim = (x as i16 + 5, y as i16);
    (r, me, unit)
}

fn shots(r: &BattleRunner) -> u32 {
    r.sim.cues.loosed(WeaponClass::Catapult) as u32
}

/// `:1823` fires at `swingTimer == 100`, `:1865` wraps it past 179. Ablation: fire at 101 or wrap at 100.
#[test]
fn a_man_in_state_12_fires_at_the_aim_cell_every_hundred_and_eighty_ticks() {
    let (mut r, me, _) = catapult();
    for _ in 0..99 {
        assert!(r.engine_fire_tick(me));
    }
    assert_eq!(shots(&r), 0);
    r.engine_fire_tick(me);
    assert_eq!(shots(&r), 1, "the hundredth tick");
    for _ in 100..180 {
        r.engine_fire_tick(me);
    }
    let sim = r.fighters[me].sim;
    assert_eq!(r.sim.figures[sim].reload_counter, 0, "wrapped after 179");
    for _ in 0..100 {
        r.engine_fire_tick(me);
    }
    assert_eq!(shots(&r), 2);
}

/// `:1801-1805` seeds `tg2` from the unit's aim while it is zero. Ablation: drop the seed and he aims at (0, 0).
#[test]
fn he_takes_the_units_aim_point_for_his_own() {
    let (mut r, me, unit) = catapult();
    let aim = r.units.get(unit).aim;
    r.engine_fire_tick(me);
    assert_eq!(r.fighters[me].tg2, (aim.0 as u8, aim.1 as u8));
}

/// `:1808-1815` walks toward `tg2` while it is beyond `range >> 3`, and does not count the timer.
/// Ablation: drop the `> range` return in `engine_fire_tick`; he fires from out of range.
#[test]
fn out_of_range_he_walks_toward_the_aim_and_does_not_count() {
    let (mut r, me, _) = catapult();
    let (x, y) = (r.fighters[me].x, r.fighters[me].y);
    r.fighters[me].tg2 = if x >= 21 { (x - 21, y) } else { (x + 21, y) };
    assert!(!r.engine_fire_tick(me), "the walk is the caller's");
    assert_eq!(r.fighters[me].target, r.fighters[me].tg2);
    assert_eq!(r.sim.figures[r.fighters[me].sim].reload_counter, 0);
}

/// `:1866-1876`: an engaged AI catapult sends its unit to the staging cell with `orders = 0x1b`.
/// A human's carries on. Ablation: drop the `owner_is_human` test.
#[test]
fn an_engaged_ai_catapult_withdraws_and_a_humans_goes_on_firing() {
    let (mut r, me, unit) = catapult();
    let sim = r.fighters[me].sim;
    r.ai_field.castle_approach[5] = [(33, 44); 4];
    r.ai_field.staging = [(1, 1); 4];
    r.sim.figures[sim].engaged = true;
    r.sim.figures[sim].owner_is_human = true;
    r.engine_fire_tick(me);
    assert!(r.sim.figures[sim].engaged, "he fired and stayed engaged");
    assert_eq!(r.sim.figures[sim].reload_counter, 1);
    r.sim.figures[sim].owner_is_human = false;
    r.engine_fire_tick(me);
    assert!(!r.sim.figures[sim].engaged);
    assert_eq!((r.units.get(unit).target_x, r.units.get(unit).target_y), (33, 44));
    assert_eq!(r.units.get(unit).orders, 0x1b);
    assert_eq!(r.sim.figures[sim].reload_counter, 1, "that tick did not count");
}

/// A man in range stands where he is: `Modern`'s arrival test reads `target`. [D]
/// Ablation: drop the `target = (x, y)` write in `engine_fire_tick`.
#[test]
fn standing_in_range_he_has_arrived() {
    let (mut r, me, _) = catapult();
    let (x, y) = (r.fighters[me].x, r.fighters[me].y);
    r.fighters[me].target = (x + 3, y);
    r.engine_fire_tick(me);
    assert_eq!(r.fighters[me].target, (x, y));
}

fn bytes(r: &BattleRunner) -> Vec<u8> {
    let mut out = Canonical::recording();
    r.encode(&mut out);
    out.finish().bytes.expect("a recording encoder keeps its bytes")
}

/// The aim block rides bit 6 of the size byte: it round-trips, and a battle with no aim writes none.
/// Ablation: drop the block from `encode` and the first assertion fails.
#[test]
fn the_aim_survives_a_save_and_a_battle_without_one_writes_no_block() {
    let (mut r, me, unit) = catapult();
    r.fighters[me].tg2 = (12, 34);
    let back = BattleRunner::decode(&mut Reader::new(&bytes(&r))).expect("our own bytes");
    assert_eq!(back.fighters[me].tg2, (12, 34));
    assert_eq!(back.units.get(unit).aim, r.units.get(unit).aim);
    let with = bytes(&r).len();
    r.fighters[me].tg2 = (0, 0);
    r.units.get_mut(unit).aim = (0, 0);
    assert!(bytes(&r).len() < with, "no aim, no block");
}

/// A save from before #378 has no aim block: a man already in state 12 aims at his unit's destination. [D]
/// Ablation: drop the `else` arm of the aim block in `BattleRunner::decode`.
#[test]
fn a_save_without_an_aim_block_aims_at_the_units_destination() {
    let (mut r, _, unit) = catapult();
    r.units.get_mut(unit).aim = (0, 0);
    r.units.get_mut(unit).target_x = 31;
    r.units.get_mut(unit).target_y = 22;
    let back = BattleRunner::decode(&mut Reader::new(&bytes(&r))).expect("an old save");
    assert_eq!(back.units.get(unit).aim, (31, 22));
}

/// `BattleMan_Step(1)` returns on the landing frame (`00480000.c:1880`, `:6404`) `[V]`. Ablation: `bombarding` out of the
/// landing test in `step_one`.
#[test]
fn a_catapult_that_was_moving_decides_the_frame_after_it_lands() {
    let (mut r, me, _) = catapult();
    let sim = r.fighters[me].sim;
    r.fighters[me].progress.begin_crossing();
    while !r.fighters[me].progress.free {
        r.step_one(me);
    }
    assert_eq!((r.fighters[me].tg2, r.sim.figures[sim].reload_counter), ((0, 0), 0));
    r.step_one(me);
    assert_eq!(r.sim.figures[sim].reload_counter, 1);
}
