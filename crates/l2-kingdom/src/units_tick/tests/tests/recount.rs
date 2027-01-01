//! `Army_RecountCountyTroops` (`0x004AD6C0`) ends in `Ration_Apply`, `Grain_LabourEstimate` and `Herd_LabourEstimate`
//! on every county (`004a0000.c:5649-5653`), read at each caller [V]. #461.
use super::*;
use crate::map::{index, terrain};
use crate::station;

/// Army foraging on, 500 people on 100 cows: the dairy feeds the people and every 10 troops eat one cow.
fn foraging() -> Kingdom {
    let mut k = kingdom();
    k.options.armies_eat = true;
    k.counties[2].owner = 1;
    for c in &mut k.counties[1..=2] {
        c.pop_band = c.compute_pop_band();
        c.herd = 100;
        c.grain = 5_000;
        c.ration_wanted = 3;
        c.ration_split = 100;
        c.castle_type = 1;
    }
    let i = index(20, 20);
    k.campaign.map.flags[i] |= flags::SETTLEMENT;
    k.campaign.map.terrain[i] = terrain::CASTLE_PLOT + 1;
    k
}

fn eaten(k: &Kingdom) -> (i32, i32) {
    (k.counties[1].herd_eaten, k.counties[2].herd_eaten)
}

fn forget(k: &mut Kingdom) {
    for c in &mut k.counties[1..=2] {
        (c.herd_eaten, c.grain_change_expected, c.herd_change_expected) = (777, 777, 777);
    }
}

fn no_forecast_is_stale(k: &Kingdom) {
    for c in &k.counties[1..=2] {
        assert!(c.herd_eaten != 777 && c.grain_change_expected != 777 && c.herd_change_expected != 777);
    }
}

fn cross(k: &mut Kingdom, id: usize) {
    movement::order_move(&k.campaign.map, &mut k.campaign.units, id, (33, 10), movement::Routing::Direct).unwrap();
    k.army_recount_troops();
    assert_eq!(eaten(k), (10, 0));
    k.tick_units();
    assert_eq!(k.campaign.units.get(id).map(|u| u.county), Some(2));
}

/// `Army_Tick` (`00460000.c:4087-4089`). Ablation: `army_recount_troops` in `step_one`'s border crossing.
#[test]
fn an_army_eats_in_the_county_it_marches_into_at_once() {
    let mut k = foraging();
    let a = army(&mut k, 1, 31, 10);
    cross(&mut k, a);
    assert_eq!(eaten(&k), (0, 10));
}

/// `PeasantMob_Tick` (`00460000.c:4132-4134`) recounts, then writes the mob's county. B339. Ablation: the
/// `MobCountsWhereItWas` test in `step_one`, either way.
#[test]
fn a_mob_is_fed_by_the_county_it_left_until_the_next_recount_unless_fixed() {
    for (reproduced, at_once) in [(true, (10, 0)), (false, (0, 10))] {
        let mut k = foraging();
        k.options.quirks.set_reproduced(l2_net::Quirk::MobCountsWhereItWas, reproduced);
        let mut m = Unit::new(UnitKind::PeasantMob, OWNERLESS, 31, 10);
        (m.men, m.county, m.moving, m.player_driven) = (100, 1, true, true);
        let id = k.campaign.units.spawn(m).unwrap();
        cross(&mut k, id);
        assert_eq!(eaten(&k), at_once);
        k.army_recount_troops();
        assert_eq!(eaten(&k), (0, 10));
    }
}

/// `PeasantMob_Tick` (`00460000.c:4122`) frees a mob under 30 men with `FUN_0046F0A9`.
/// Ablation: `army_recount_troops` after the mob's `units.remove` in `tick_units`.
#[test]
fn a_mob_too_small_to_last_has_every_county_priced_again() {
    let mut k = foraging();
    let mut m = Unit::new(UnitKind::PeasantMob, OWNERLESS, 5, 10);
    (m.men, m.county) = (20, 1);
    let id = k.campaign.units.spawn(m).unwrap();
    k.army_recount_troops();
    assert_eq!(eaten(&k), (2, 0));
    forget(&mut k);
    k.tick_units();
    assert!(k.campaign.units.get(id).is_none());
    assert_eq!(eaten(&k), (0, 0));
    no_forecast_is_stale(&k);
}

/// `Army_GarrisonApply` (`004a0000.c:3216`) and `FUN_00437535` (`00430000.c:4175`): a garrison eats nothing [V].
/// Ablation: `recount_troops` in `station::enter`, or in `turn_out`.
#[test]
fn an_army_stops_eating_in_its_castle_and_starts_again_outside() {
    let mut k = foraging();
    let a = army(&mut k, 1, 21, 20);
    k.army_recount_troops();
    assert_eq!(eaten(&k), (10, 0));
    let restore = k.restore();
    let field = station::field_army(&k.campaign.units, a).unwrap();
    let Kingdom { tables, counties, realms, campaign, .. } = &mut k;
    let (units, names, bands) = (&mut campaign.units, &mut campaign.names, &mut campaign.mercenaries);
    station::enter(tables, &campaign.map, counties, realms, units, names, bands, field, 1, 0, restore);
    assert_eq!(eaten(&k), (0, 0));
    forget(&mut k);
    k.leave_castle(station::garrison(&k.campaign.units, a).unwrap());
    assert_eq!(eaten(&k), (10, 0));
    no_forecast_is_stale(&k);
}

/// `Army_Destroy` (`0x004AA039`) through `FUN_0046F0A9` (`00460000.c:9003`), here in a merge.
/// Ablation: `recount_troops` in `destroy`.
#[test]
fn a_destroyed_army_has_every_county_priced_again() {
    let mut k = foraging();
    k.realms[2].in_play = true;
    let a = army(&mut k, 2, 5, 10);
    army(&mut k, 2, 6, 10);
    movement::order_move(&k.campaign.map, &mut k.campaign.units, a, (8, 10), movement::Routing::Direct).unwrap();
    forget(&mut k);
    k.tick_units();
    assert_eq!(eaten(&k), (20, 0));
    no_forecast_is_stale(&k);
}

/// `Unit_EnterOccupiedTile` (`00460000.c:4309`) frees a taken transport with `FUN_0046F0A9`.
/// Ablation: `army_recount_troops` in `enter_occupied`.
#[test]
fn a_taken_transport_has_every_county_priced_again() {
    let mut k = foraging();
    k.realms[2].in_play = true;
    let a = army(&mut k, 1, 5, 10);
    k.campaign.units.spawn(Unit::new(UnitKind::Transport, 2, 6, 10)).unwrap();
    movement::order_move(&k.campaign.map, &mut k.campaign.units, a, (8, 10), movement::Routing::Direct).unwrap();
    forget(&mut k);
    k.tick_units();
    assert_eq!(eaten(&k), (10, 0));
    no_forecast_is_stale(&k);
}

/// `Transport_Deliver` (`0x004296B5`, `00420000.c:3557`) frees the cart with `FUN_0046F0A9`: 40 more cows give dairy at once.
/// Ablation: `army_recount_troops` after the transport's `units.remove` in `step_one`.
#[test]
fn a_delivered_herd_is_in_the_forecast_at_once() {
    let mut k = foraging();
    k.campaign.map.set_flags(33, 10, flags::CASTLE);
    let mut t = Unit::new(UnitKind::Transport, 1, 31, 10);
    (t.county, t.cargo_county, t.men, t.needs_destination, t.player_driven) = (1, 2, 40, false, true);
    t.troops[2] = 40;
    let id = k.campaign.units.spawn(t).unwrap();
    movement::order_move(&k.campaign.map, &mut k.campaign.units, id, (33, 10), movement::Routing::Direct).unwrap();
    forget(&mut k);
    for _ in 0..40 {
        k.tick_units();
    }
    assert!(k.campaign.units.get(id).is_none());
    assert_eq!((k.counties[2].herd, k.counties[2].herd_available), (140, 140));
    no_forecast_is_stale(&k);
}
