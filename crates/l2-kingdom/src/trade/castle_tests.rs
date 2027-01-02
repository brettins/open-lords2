//! `Merchant_Trade` (`0x004284CE`, `00420000.c:3167`) hands a castle under construction its wood and stone. #540.
use super::*;
use crate::kingdom::Kingdom;
use crate::tables::JOB_CASTLE_BUILDING;
use l2_net::Quirks;

/// County 1 of realm 1, 500 people, a palisade (400 wood, 40 stone) ordered with `wood` and `stone` in store.
fn site(wood: i32, stone: i32) -> Kingdom {
    let mut k = Kingdom::new(1);
    k.county_count = 1;
    (k.realms[1].gold, k.realms[1].wood, k.realms[1].stone) = (10_000, wood, stone);
    let Kingdom { tables, counties, realms, .. } = &mut k;
    let c = &mut counties[1];
    (c.owner, c.population, c.ration_wanted) = (1, 500, 3);
    c.pop_band = c.compute_pop_band();
    (c.grain, c.industry_share) = (5_000, 50);
    assert!(crate::industry::order_castle(tables, c, &mut realms[1], 1, Quirks::FAITHFUL));
    k
}

fn owed(k: &Kingdom) -> (i32, i32) {
    (k.counties[1].castle_wood_owed, k.counties[1].castle_stone_owed)
}

/// Ablations: `deliver_castle_materials` in `trade::close`; the same call moved below `labour::settle` leaves no builders.
#[test]
fn the_stone_that_completes_the_bill_goes_to_the_castle_and_calls_the_builders() {
    let mut k = site(400, 0);
    assert_eq!((owed(&k), k.counties[1].labour[JOB_CASTLE_BUILDING]), ((0, 40), 0));
    let q = quote(&k.tables, Good::Stone, 100);
    trade(&mut k, Order::buy(Good::Stone, 30, q, 1, 1)).unwrap();
    assert_eq!((owed(&k), k.realms[1].stone, k.counties[1].labour[JOB_CASTLE_BUILDING]), ((0, 10), 0, 0));
    trade(&mut k, Order::buy(Good::Stone, 30, q, 1, 1)).unwrap();
    assert_eq!((owed(&k), k.realms[1].stone), ((0, 0), 20));
    assert!(k.counties[1].labour[JOB_CASTLE_BUILDING] > 0);
}

/// `:3167` stands outside every branch on the good and the direction. Ablation: `deliver_castle_materials` in `trade::close`.
#[test]
fn any_trade_sends_what_the_realm_has_even_a_sale() {
    let mut k = site(0, 0);
    k.realms[1].wood = 150;
    let q = quote(&k.tables, Good::Timber, 100);
    trade(&mut k, Order::sell(Good::Timber, 10, q, 1, 1)).unwrap();
    assert_eq!((owed(&k), k.realms[1].wood), ((260, 40), 0));
    k.realms[1].stone = 5;
    let q = quote(&k.tables, Good::Ale, 100);
    trade(&mut k, Order::buy(Good::Ale, 1, q, 1, 1)).unwrap();
    assert_eq!((owed(&k), k.realms[1].stone), ((260, 35), 0));
}

/// Ablation: the `castle_degraded` test, then the `owner` test, in `deliver_castle_materials`.
#[test]
fn a_finished_castle_and_an_unowned_county_take_nothing() {
    for (degraded, owner) in [(0, 1), (1, 0)] {
        let mut k = site(0, 0);
        (k.counties[1].castle_degraded, k.counties[1].owner) = (degraded, owner);
        for r in &mut k.realms {
            (r.wood, r.stone) = (100, 100);
        }
        let q = quote(&k.tables, Good::Ale, 100);
        trade(&mut k, Order::buy(Good::Ale, 1, q, 1, 1)).unwrap();
        assert_eq!(owed(&k), (400, 40));
        assert!(k.realms.iter().all(|r| (r.wood, r.stone) == (100, 100)));
    }
}

/// B403, C480, [D] ours. Ablations in `pay_other_castles`: the call to `deliver_castle_materials`, `settle`, the owner
/// test, `castle_materials_percent`, and `.rev()` on the counties.
#[test]
fn a_persons_trade_elsewhere_pays_their_other_castles_lowest_county_first() {
    let mut k = Kingdom::new(1);
    k.county_count = 4;
    k.realms[1].stone = 1_000;
    let Kingdom { tables, counties, realms, .. } = &mut k;
    for id in 1..=4 {
        let c = &mut counties[id];
        (c.owner, c.population, c.ration_wanted) = (if id == 4 { 2 } else { 1 }, 500, 3);
        c.pop_band = c.compute_pop_band();
        (c.grain, c.industry_share) = (5_000, 50);
        if id > 1 {
            assert!(crate::industry::order_castle(tables, c, &mut realms[1], 1, Quirks::FAITHFUL));
            c.labour[JOB_CASTLE_BUILDING] = 7;
        }
    }
    let state = |k: &Kingdom| [2, 3, 4].map(|i| k.counties[i].castle_wood_owed);
    k.realms[1].wood = 500;
    pay_other_castles(&mut k, 1, 2);
    assert_eq!((state(&k), k.realms[1].wood), ([400, 0, 400], 100), "the county traded in is the trade's own");
    assert!(k.counties[3].labour[JOB_CASTLE_BUILDING] > 7, "the paid castle gets its builders");

    k.counties[3].castle_wood_owed = 400;
    k.realms[1].wood = 500;
    k.counties[3].labour[JOB_CASTLE_BUILDING] = 7;
    pay_other_castles(&mut k, 1, 1);
    assert_eq!((state(&k), k.realms[1].wood), ([0, 300, 400], 0));
    assert_eq!(k.counties[3].labour[JOB_CASTLE_BUILDING], 7, "a castle still short keeps the workers put there");
}

/// C480: the county traded in is estimated before the other castles take the wood, so `FUN_00448648` runs after them.
/// Ablation: `refresh_blacksmiths` in `pay_other_castles`.
#[test]
fn a_smithy_forecasts_on_the_wood_the_castles_leave() {
    let mut k = site(400, 40);
    k.county_count = 2;
    let weapon = (0..6).find(|&w| k.tables.weapon[w].wood > 0 && k.tables.weapon[w].iron == 0).expect("an all-wood weapon");
    let c = &mut k.counties[2];
    (c.owner, c.population, c.ration_wanted, c.industry_share, c.grain, c.weapon_type) = (1, 500, 3, 100, 5_000, weapon);
    c.pop_band = c.compute_pop_band();
    c.industry[2].enabled = true;
    c.labour_share[crate::tables::JOB_BLACKSMITH] = 100;
    k.counties[1].castle_wood_owed = 400;
    k.realms[1].wood = 390;
    let q = quote(&k.tables, Good::Timber, 100);
    trade(&mut k, Order::buy(Good::Timber, 10, q, 1, 2)).unwrap();
    assert!(k.counties[2].industry[2].next_season > 0, "setup: a smithy with wood");
    pay_other_castles(&mut k, 1, 2);
    assert_eq!((k.realms[1].wood, k.counties[2].industry[2].next_season), (0, 0));
}
