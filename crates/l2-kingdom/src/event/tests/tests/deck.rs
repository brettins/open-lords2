use super::*;
use super::super::*;
use std::collections::BTreeSet;

#[test]
fn the_deck_holds_exactly_the_twenty_four_dispatched_ids() {
    let dealt: BTreeSet<u16> = EVENT_DECK.iter().map(|(_, k)| k.id()).collect();
    let handled: BTreeSet<u16> = EVENT_KINDS.iter().map(|k| k.id()).collect();
    assert_eq!(dealt, handled);
    assert_eq!(handled.len(), 24);
}

#[test]
fn the_ids_are_the_two_contiguous_runs_the_document_names() {
    let ids: Vec<u16> = EVENT_KINDS.iter().map(|k| k.id()).collect();
    assert_eq!(ids[..8], (0x87..=0x8E).collect::<Vec<u16>>()[..]);
    assert_eq!(ids[8..], (0x12E..=0x13D).collect::<Vec<u16>>()[..]);
    for pair in ids.windows(2) {
        assert!(pair[1] > pair[0], "the kinds are in ascending id order");
    }
}

#[test]
fn every_dealt_slot_sits_at_the_end_of_a_group_of_eight() {
    for (slot, kind) in EVENT_DECK {
        assert_eq!(slot % 8, 7, "{} is at slot {slot}", kind.name());
        assert!(slot < EVENT_DECK_SLOTS);
    }
    for pair in EVENT_DECK.windows(2) {
        assert!(pair[1].0 > pair[0].0, "the deck is in slot order");
    }
}

#[test]
fn two_events_are_dealt_twice_and_the_rest_once() {
    let mut doubled: Vec<&str> = Vec::new();
    for kind in EVENT_KINDS {
        let n = EVENT_DECK.iter().filter(|(_, k)| *k == kind).count();
        assert!(n == 1 || n == 2, "{} appears {n} times", kind.name());
        if n == 2 {
            doubled.push(kind.name());
        }
    }
    doubled.sort_unstable();
    assert_eq!(doubled, vec!["Grain found.", "Plague."]);
    assert_eq!(EVENT_DECK.len(), 26);
}

#[test]
fn about_one_county_season_in_ten_draws_anything() {
    let filled = (0..EVENT_DECK_SLOTS).filter(|s| deck_slot(*s).is_some()).count();
    assert_eq!(filled, EVENT_DECK.len());
    assert_eq!(EVENT_DECK_SLOTS - filled, 230, "230 empty slots");
}

#[test]
fn only_a_human_county_after_1268_is_eligible() {
    let c = county(1);
    assert!(!eligible(T, &c, true, 1268), "the first year is excluded");
    assert!(eligible(T, &c, true, 1269));
    assert!(!eligible(T, &c, false, 1269), "an AI county never draws");
    assert!(!eligible(T, &county(0), true, 1269), "nor an unowned one");
}

#[test]
fn four_events_hit_harder_in_winter_than_in_summer() {
    let hit = |k: EventKind, s: Season| match k.effect(s) {
        Effect::PopulationPct(p) | Effect::GrainPct(p) => p,
        other => panic!("{other:?} is not a percentage"),
    };
    assert_eq!(hit(EventKind::Plague, Season::Summer), -20);
    assert_eq!(hit(EventKind::Plague, Season::Winter), -40);
    assert_eq!(hit(EventKind::Rats, Season::Autumn), -45, "the harvest is in the barn");
    assert_eq!(hit(EventKind::Rats, Season::Summer), -25);
    assert_eq!(hit(EventKind::GrainFound, Season::Spring), 40);
    assert_eq!(hit(EventKind::GrainFound, Season::Winter), 15);
    assert_eq!(hit(EventKind::WeddingFever, Season::Spring), 60);
    assert_eq!(hit(EventKind::WeddingFever, Season::Winter), 30);
}

#[test]
fn every_effect_fits_the_signed_byte_the_original_stores_it_in() {
    for kind in EVENT_KINDS {
        for season in Season::ALL {
            if let Effect::PopulationPct(p) | Effect::GrainPct(p) | Effect::HerdPct(p) =
                kind.effect(season)
            {
                assert!((-128..=127).contains(&p), "{} gives {p}", kind.name());
            }
        }
    }
}

#[test]
fn a_failed_guard_changes_nothing_at_all() {
    let mut c = county(1);
    c.herd = 39; // one short of Wolves' guard
    let before = c.clone();
    let mut purse = RealmPurse::default();
    assert!(!fire(&mut c, 1, &mut purse, EventKind::Wolves, Season::Spring, Q, &mut crate::map::CampaignMap::default()));
    assert_eq!(c, before);
    assert!(!c.event_fired);
    assert_eq!(c.event_id, 0);

    c.herd = 40;
    assert!(fire(&mut c, 1, &mut purse, EventKind::Wolves, Season::Spring, Q, &mut crate::map::CampaignMap::default()));
    assert_eq!(c.event_herd_pct, -40);
    assert!(c.event_fired);
    assert_eq!(c.event_id, 0x89);
}

#[test]
fn stop_thief_sets_the_gate_that_zeroes_the_tax_take() {
    let mut c = county(1);
    c.tax_shown = 9;
    let mut purse = RealmPurse::default();
    assert!(!fire(&mut c, 1, &mut purse, EventKind::StopThief, Season::Spring, Q, &mut crate::map::CampaignMap::default()));
    assert!(!c.tax_suppressed, "not worth robbing");

    c.tax_shown = 10;
    assert!(fire(&mut c, 1, &mut purse, EventKind::StopThief, Season::Spring, Q, &mut crate::map::CampaignMap::default()));
    assert!(c.tax_suppressed);

    c.population = 1000;
    c.tax_rate = 10;
    c.castle_type = 0;
    assert_eq!(crate::tax::collect(T, &mut c, 0, Q), 0, "the collectors were waylaid");
}

#[test]
fn no_bull_stops_the_herd_growing_rather_than_doubling_it() {
    let furnish = |c: &mut County| {
        c.herd = 50;
        c.fields_cattle = 5;
        c.labour[T.job.cattle_farming] = 150; // three a head
        c.herd_crowding = crate::land::herd_crowding(T, c.herd, c.fields_cattle);
        c.weather = crate::tables::Weather::Sunny; // +5% if anything grew
    };

    let mut spared = county(1);
    furnish(&mut spared);
    crate::land::herd_season_tick(T, &mut spared, Season::Spring as u8, Season::Summer as u8);
    assert!(spared.herd > 50, "the same county calves when the bull is alive: {}", spared.herd);

    let mut c = county(1);
    furnish(&mut c);
    let mut purse = RealmPurse::default();
    assert!(fire(&mut c, 1, &mut purse, EventKind::NoBull, Season::Spring, Q, &mut crate::map::CampaignMap::default()));
    assert_eq!(c.event_herd_pct, HERD_NO_GROWTH);

    crate::land::herd_season_tick(T, &mut c, Season::Spring as u8, Season::Summer as u8);
    assert_eq!(c.herd, 50, "no growth, and certainly not +99%");
}

#[test]
fn no_bull_does_not_stop_an_understaffed_herd_dying() {
    let mut c = county(1);
    c.herd = 10_000;
    c.fields_cattle = 100; // density 100: massive overcrowding
    c.labour[T.job.cattle_farming] = 0; // and nobody tending it
    c.herd_crowding = crate::land::herd_crowding(T, c.herd, c.fields_cattle);
    c.weather = crate::tables::Weather::Sunny;
    c.event_herd_pct = HERD_NO_GROWTH;
    crate::land::herd_season_tick(T, &mut c, Season::Summer as u8, Season::Autumn as u8);
    assert_eq!(c.herd, 10_000 - 4_000, "(7 + 33) per 10,000 of 100x the herd, uncontested");
}

#[test]
fn the_plague_knocks_a_perfect_county_into_the_sick_band() {
    let mut c = county(1);
    c.population = 500;
    c.health_meter = 100;
    c.health_band = 4;
    let mut purse = RealmPurse::default();
    assert!(fire(&mut c, 1, &mut purse, EventKind::Plague, Season::Winter, Q, &mut crate::map::CampaignMap::default()));
    assert_eq!(c.event_population_pct, -40);
    assert_eq!(c.health_meter, 25, "clamped down to 25, not 100 - 20");
    // C273. Ablation: re-band in `effects.rs`'s `Effect::Health` arm.
    assert_eq!(c.health_band, 4, "FUN_00448F6F stores the meter only");
    c.ration_achieved = 3;
    crate::health::update(&crate::tables::Tables::DEFAULT, &mut c, false, Q);
    assert_eq!((c.health_meter, c.health_band), (24, 1), "Perfect's -1, then Sick");
}

#[test]
fn a_found_weapon_is_chosen_by_the_county_id_not_by_the_blacksmith() {
    for id in 1..=16usize {
        let mut c = county(1);
        c.weapon_type = 5; // armour: what the county actually makes
        let mut purse = RealmPurse::default();
        assert!(fire(&mut c, id, &mut purse, EventKind::WeaponsFound, Season::Spring, Q, &mut crate::map::CampaignMap::default()));
        let slot = weapon_slot(id, c.weapon_type, Q);
        assert_eq!(purse.weapons[slot], 25, "county {id}");
        assert_ne!(slot, 0, "slot 0, the crossbow, is unreachable");
        assert_ne!(slot, 5, "and it is never what the county makes here");
    }
}

#[test]
fn the_three_thefts_are_guarded_on_there_being_something_to_take() {
    let mut c = county(1);
    let mut purse = RealmPurse { gold: 499, wood: 299, ..RealmPurse::default() };
    purse.weapons[weapon_slot(1, c.weapon_type, Q)] = 24;
    assert!(!fire(&mut c, 1, &mut purse, EventKind::Fraud, Season::Spring, Q, &mut crate::map::CampaignMap::default()));
    assert!(!fire(&mut c, 1, &mut purse, EventKind::Termites, Season::Spring, Q, &mut crate::map::CampaignMap::default()));
    assert!(!fire(&mut c, 1, &mut purse, EventKind::Corruption, Season::Spring, Q, &mut crate::map::CampaignMap::default()));
    assert_eq!((purse.gold, purse.wood), (499, 299));

    purse = RealmPurse { gold: 500, wood: 300, ..RealmPurse::default() };
    purse.weapons[weapon_slot(1, c.weapon_type, Q)] = 25;
    assert!(fire(&mut c, 1, &mut purse, EventKind::Fraud, Season::Spring, Q, &mut crate::map::CampaignMap::default()));
    assert!(fire(&mut c, 1, &mut purse, EventKind::Termites, Season::Spring, Q, &mut crate::map::CampaignMap::default()));
    assert!(fire(&mut c, 1, &mut purse, EventKind::Corruption, Season::Spring, Q, &mut crate::map::CampaignMap::default()));
    assert_eq!((purse.gold, purse.wood), (0, 0));
    assert_eq!(purse.weapons[weapon_slot(1, c.weapon_type, Q)], 0);
}

/// Ablation: the `paint_tile` call in `restore_waste_field`.
#[test]
fn mother_nature_turns_the_first_waste_field_tile_fallow() {
    let (mut c, mut map) = locust_county(&[2, 0, 0]);
    let mut purse = RealmPurse::default();
    assert!(fire(&mut c, 1, &mut purse, EventKind::MotherNature, Season::Spring, Q, &mut map));
    assert_eq!(terrains(&c, &map, 3), [2, 1, 0]);
}

/// Ablation: `return false` on no tile in `restore_waste_field`.
#[test]
fn mother_nature_with_no_waste_field_is_cancelled() {
    let (mut c, mut map) = locust_county(&[2, 1, 0x19]);
    let mut purse = RealmPurse::default();
    assert!(!fire(&mut c, 1, &mut purse, EventKind::MotherNature, Season::Spring, Q, &mut map));
    assert_eq!(terrains(&c, &map, 3), [2, 1, 0x19]);
    assert_eq!((c.event_fired, c.event_id), (false, 0));
}

fn locust_county(terrains: &[u8]) -> (County, crate::map::CampaignMap) {
    let mut c = county(1);
    let mut map = crate::map::CampaignMap::default();
    for (slot, &t) in terrains.iter().enumerate() {
        let tile = crate::map::index(10 + slot as u8, 10);
        c.set_field_tile(slot + 1, Some(tile));
        map.terrain[tile] = t;
    }
    (c, map)
}

fn terrains(c: &County, map: &crate::map::CampaignMap, n: usize) -> Vec<u8> {
    (1..=n).map(|slot| map.terrain[c.field_tile(slot).unwrap()]).collect()
}

/// Ablation: `growing.contains(..)` in `ruin_growing_field`.
#[test]
fn locusts_ruin_the_first_growing_field_tile_and_leave_the_counts() {
    let (mut c, mut map) = locust_county(&[0x0F, 2, 7, 0x0E]);
    let mut purse = RealmPurse::default();
    assert!(fire(&mut c, 1, &mut purse, EventKind::Locusts, Season::Summer, Q, &mut map));
    assert_eq!(terrains(&c, &map, 4), [0x0F, 2, 0, 0x0E]);
    assert_eq!(c.fields_grain, 0, "County_RecountFieldsAll moves the count, not the event");
    assert!(c.event_fired);
}

/// Ablation: `return false` on no tile in `ruin_growing_field`.
#[test]
fn locusts_with_no_growing_field_are_cancelled() {
    let (mut c, mut map) = locust_county(&[2, 1, 0x0F]);
    c.fields_grain = 1;
    let mut purse = RealmPurse::default();
    assert!(!fire(&mut c, 1, &mut purse, EventKind::Locusts, Season::Summer, Q, &mut map));
    assert_eq!(terrains(&c, &map, 3), [2, 1, 0x0F]);
    assert_eq!((c.event_fired, c.event_id), (false, 0));
}
