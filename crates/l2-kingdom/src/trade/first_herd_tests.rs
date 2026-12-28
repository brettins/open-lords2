//! `Merchant_Trade` (`0x004284CE`, `00420000.c:3168-3176`) lays the pasture and deals the jobs. #521.
use super::*;
use crate::field::terrain;
use crate::kingdom::Kingdom;
use crate::map::index;
use crate::tables::JOB_CATTLE_FARMING;

/// County 1, 500 people and no cattle, with four fields of `ground`.
fn town(ground: u8) -> Kingdom {
    let mut k = Kingdom::new(1);
    k.county_count = 1;
    k.realms[1].gold = 10_000;
    let c = &mut k.counties[1];
    c.owner = 1;
    c.population = 500;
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

/// Ablations: `ensure_pasture` or `labour::settle` in `trade`; the first `estimate` in `labour::settle`.
#[test]
fn a_first_herd_bought_gets_a_pasture_and_dairy_maids_at_once() {
    let mut k = town(terrain::FALLOW);
    let q = quote(&k.tables, Good::Cattle, 100);
    trade(&mut k, Order::buy(Good::Cattle, 60, q, 1, 1)).unwrap();
    let c = &k.counties[1];
    assert_eq!((c.herd, c.fields_cattle, c.fields_fallow), (60, 1, 3));
    assert_eq!((c.labour[JOB_CATTLE_FARMING], c.labour_useful[JOB_CATTLE_FARMING]), (118, 118));
    assert_eq!((c.herd_crowding, c.herd_change_expected), (40, -21));
}

/// `:3171-3176` run on a sale too. Ablation: `labour::settle` in `trade`.
#[test]
fn selling_the_whole_herd_sends_the_dairy_maids_home() {
    let mut k = town(terrain::PASTURE);
    (k.counties[1].herd, k.counties[1].labour[JOB_CATTLE_FARMING]) = (60, 118);
    let q = quote(&k.tables, Good::Cattle, 100);
    trade(&mut k, Order::sell(Good::Cattle, 60, q, 1, 1)).unwrap();
    let c = &k.counties[1];
    assert_eq!((c.herd, c.labour[JOB_CATTLE_FARMING]), (0, 0));
}
