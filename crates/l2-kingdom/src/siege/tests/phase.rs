#![allow(unused_imports)]
use super::*;
use super::orders::*;
use super::super::*;
use crate::unit::Unit;

#[test]
fn the_cursor_stops_on_the_army_whose_engines_came_in() {
    let (counties, realms, mut units) = besieged_county();
    let slow = besieger(&mut units, 100);
    let fast = besieger(&mut units, 400);
    begin_siege(T, &counties, &realms, &mut units, slow, 4, 1).unwrap();
    units.get_mut(slow).unwrap().besieging_county = 4;
    units.get_mut(fast).unwrap().besieging_county = 4;
    units.get_mut(slow).unwrap().engines[0].ordered = 4; // 800 over 100 men
    units.get_mut(fast).unwrap().engines[0].ordered = 1; // 200 over 400 men
    recompute_build_time(&mut units, slow);
    recompute_build_time(&mut units, fast);

    let mut cursor = SiegeCursor { at: 1, count: 2 };
    assert_eq!(tick_phase(&mut cursor, &mut units), Some(fast));
    assert_eq!(cursor.at, fast, "the cursor is left on the army that is ready");
    assert_eq!(units.get(slow).unwrap().siege_seasons_left, 7, "800-100 over 100");
}

#[test]
fn the_phase_opens_by_breaking_links_that_no_longer_agree() {
    let (mut counties, mut realms, mut units) = besieged_county();
    let army = besieger(&mut units, 400);
    begin_siege(T, &counties, &realms, &mut units, army, 4, 1).unwrap();

    let garrison = counties[4].garrison_unit();
    let g = crate::station::garrison(&units, garrison).unwrap();
    let map = crate::map::CampaignMap::empty();
    let mut names = crate::unit::ArmyNames::new();
    crate::station::leave(T, &map, &mut counties, &mut realms, &mut units, &mut names, &mut crate::mercenary::MercenaryBands::none(), g, 1, crate::conquest::Restore::NEUTRAL);
    start_phase(&counties, &mut units);
    assert_eq!(units.get(army).unwrap().besieging_county, 0);
    // `FUN_00437535` (`0x00437535`) keeps `+0x19A` for its sortie; C311: the sweep no longer
    // reaches a garrison that left.
    assert_eq!(units.get(garrison).unwrap().besieged_by, army as u8);
}

#[test]
fn only_the_garrison_gets_oil_and_the_count_is_the_castle_level() {
    for (level, expected) in OIL_BY_CASTLE_LEVEL.iter().enumerate() {
        assert_eq!(prepare_garrison(level as u8).oil, *expected);
    }
    assert_eq!(prepare_garrison(9).oil, 0, "no default arm");

    let mut u = Unit::new(UnitKind::Army, 1, 0, 0);
    u.engines[0].ordered = 2;
    u.engines[2].ordered = 1;
    let e = prepare_besieger(&u);
    assert_eq!((e.catapults, e.siege_towers, e.battering_rams, e.oil), (2, 0, 1, 0));
}

#[test]
fn a_besieged_garrison_cannot_be_reinforced_and_may_only_sortie() {
    let (counties, realms, mut units) = besieged_county();
    let army = besieger(&mut units, 400);
    assert!(!garrison_is_besieged(&counties, &units, 4));
    begin_siege(T, &counties, &realms, &mut units, army, 4, 1).unwrap();
    assert!(garrison_is_besieged(&counties, &units, 4));
    assert_eq!(sortie_target(&units, counties[4].garrison_unit()), Some(army));
    break_siege(&counties, &mut units, army);
    assert_eq!(sortie_target(&units, counties[4].garrison_unit()), None);
}

#[test]
fn a_besieger_with_no_men_never_reports_its_engines_ready() {
    let (counties, realms, mut units) = besieged_county();
    let army = besieger(&mut units, 400);
    begin_siege(T, &counties, &realms, &mut units, army, 4, 1).unwrap();
    order_engine(&mut units, army, Engine::Catapult, 1);
    units.get_mut(army).unwrap().men = 0;
    assert!(!build_tick(&mut units, army));
    assert_eq!(units.get(army).unwrap().siege_seasons_left, 1, "unchanged, not zeroed");
}

