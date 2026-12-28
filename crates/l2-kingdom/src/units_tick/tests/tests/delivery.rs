//! `Transport_Deliver` (`0x004296B5`, `00420000.c:3546-3556`) lays the pasture and deals the jobs. #507.
use super::*;
use crate::field::terrain;
use crate::map::index;
use crate::tables::{JOB_CATTLE_FARMING, JOB_FIELD_RECLAMATION};

/// County 2, 500 people and no cattle, with four fields of `ground`.
fn town(ground: u8) -> Kingdom {
    let mut k = kingdom();
    k.campaign.map.set_flags(33, 10, flags::CASTLE);
    let c = &mut k.counties[2];
    c.owner = 1;
    c.pop_band = c.compute_pop_band();
    c.ration_wanted = 3;
    c.ration_split = 100;
    for slot in 0..4 {
        let tile = index(40 + slot as u8, 20);
        k.campaign.map.terrain[tile] = ground;
        c.set_field_tile(slot, Some(tile));
    }
    k
}

fn deliver(k: &mut Kingdom, grain: i32, cattle: i32) {
    let mut t = Unit::new(UnitKind::Transport, 1, 32, 10);
    (t.county, t.cargo_county, t.men, t.needs_destination, t.player_driven) = (1, 2, grain + cattle, false, true);
    (t.troops[0], t.troops[2]) = (grain, cattle);
    let id = k.campaign.units.spawn(t).unwrap();
    movement::order_move(&k.campaign.map, &mut k.campaign.units, id, (33, 10), movement::Routing::Direct).unwrap();
    for _ in 0..40 {
        k.tick_units();
    }
    assert!(k.campaign.units.get(id).is_none(), "unloaded");
}

/// Ablations: `ensure_pasture` in `supply::deliver`; the allocate, the crowding or the first `price` in `labour::settle`.
#[test]
fn a_first_herd_gets_a_pasture_and_dairy_maids_at_once() {
    let mut k = town(terrain::FALLOW);
    deliver(&mut k, 0, 60);
    let c = &k.counties[2];
    assert_eq!((c.herd, c.fields_cattle, c.fields_fallow), (60, 1, 3));
    assert_eq!((c.labour[JOB_CATTLE_FARMING], c.labour_useful[JOB_CATTLE_FARMING]), (118, 118));
    assert_eq!((c.herd_crowding, c.herd_change_expected), (40, -21));
}

/// `:3548` tests the county's herd, not the cargo. Ablation: the test reading `unit.troops[2]`.
#[test]
fn a_cart_of_grain_makes_a_pasture_for_a_herd_that_has_none() {
    let mut k = town(terrain::FALLOW);
    k.counties[2].herd = 20;
    deliver(&mut k, 300, 0);
    assert_eq!((k.counties[2].grain, k.counties[2].fields_cattle), (300, 1));
}

/// Ablation: the `herd > 0` test in `supply::deliver`.
#[test]
fn a_cart_of_grain_makes_no_pasture_without_cattle() {
    let mut k = town(terrain::FALLOW);
    deliver(&mut k, 300, 0);
    assert_eq!((k.counties[2].grain, k.counties[2].fields_cattle, k.counties[2].fields_fallow), (300, 0, 4));
}

/// `:3556`, the second `County_RefreshEstimates`, reads the jobs just dealt. Ablation: the last `price` in `labour::settle`.
#[test]
fn the_reclamation_forecast_counts_the_men_the_delivery_put_on_it() {
    let mut k = town(terrain::FALLOW);
    let tile = k.counties[2].field_tile(3).unwrap();
    k.campaign.map.terrain[tile] = terrain::RECLAIM_FIRST;
    deliver(&mut k, 0, 60);
    let c = &k.counties[2];
    assert_eq!((c.labour[JOB_FIELD_RECLAMATION], c.reclaim_seasons_to_next), (200, 4));
}
