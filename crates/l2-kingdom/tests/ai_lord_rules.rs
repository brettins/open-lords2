//! Five rules of the computer lords' turn, read against the original. C397.

use l2_kingdom::map::{flags, CampaignMap, MAP_TILES};
use l2_kingdom::unit::{Unit, UnitKind};
use l2_kingdom::ai_army::Mission;
use l2_kingdom::Kingdom;

const LORD: u8 = 1;
const ALLY: u8 = 2;
const ENEMY: u8 = 3;

/// `LORD` holds counties 1 to 4 and musters in 1; county 2 is the frontier.
fn kingdom() -> Kingdom {
    let mut k = Kingdom::new(1);
    assert!(k.set_county_count(5));
    let mut map = CampaignMap::empty();
    map.county = [2; MAP_TILES].into();
    for x in 0..64 {
        map.set_flags(x, 24, flags::ROAD);
    }
    k.campaign.map = map;
    k.campaign.rebuild_move_cost();
    for id in 1..=5 {
        let c = &mut k.counties[id];
        c.owner = if id == 5 { ENEMY } else { LORD };
        (c.anchor_x, c.anchor_y) = (10 * id as u8, 24);
        c.population = 300;
        c.happiness = 100;
        c.health_meter = 90;
    }
    for id in [LORD, ALLY, ENEMY] {
        let r = &mut k.realms[id as usize];
        r.in_play = true;
        r.lord = id;
        r.strength = 1;
        r.county_count = 4;
    }
    k.realms[LORD as usize].muster_county = 1;
    k
}

fn army(k: &mut Kingdom, owner: u8, men: i32, at: (u8, u8)) -> usize {
    let mut u = Unit::new(UnitKind::Army, owner, at.0, at.1);
    (u.men, u.troops[0], u.county) = (men, men, 2);
    k.campaign.units.spawn(u).expect("a free slot")
}

/// `FUN_0049E1BF` (`0x0049E1BF`, `00490000.c:6392-6400`). Ablation: the county loop in `resource_wants`.
#[test]
fn a_lord_shops_for_what_his_castles_still_need() {
    let mut k = kingdom();
    (k.realms[1].wood, k.realms[1].iron) = (100, 50);
    for (id, owed, degraded) in [(1, (30, 400), 1), (2, (5, 60), 2), (3, (900, 900), 0), (5, (900, 900), 1)] {
        let c = &mut k.counties[id];
        (c.castle_type, c.castle_degraded) = (2, degraded);
        (c.castle_wood_owed, c.castle_stone_owed) = owed;
    }
    k.run_ai_resource_wants(LORD);
    assert_eq!(k.realms[1].want, [35, 0, 0, 460], "wood, iron, unused, stone");
}

/// `FUN_0049F850` (`0x0049F850`) counts `owner == realm` alone. Ablation: `own_men_in_county` counting the ally.
#[test]
fn an_allys_army_does_not_hold_a_lords_frontier() {
    let mut k = kingdom();
    k.realms[1].ally = ALLY;
    army(&mut k, ENEMY, 300, (30, 10));
    army(&mut k, ALLY, 1_000, (32, 10));
    assert_eq!(k.run_ai_frontier(LORD).len(), 1, "the county raises its own men");

    let mut k = kingdom();
    army(&mut k, ENEMY, 300, (30, 10));
    army(&mut k, LORD, 1_000, (32, 10));
    assert!(k.run_ai_frontier(LORD).is_empty());
}

fn abandoned(merchant: bool) -> Kingdom {
    let mut k = kingdom();
    army(&mut k, ENEMY, 900, (30, 10));
    (k.counties[2].grain, k.counties[2].herd) = (400, 60);
    if merchant {
        let m = k.campaign.units.spawn(Unit::new(UnitKind::Merchant, 0, 40, 40)).unwrap();
        (k.counties[2].merchant_count, k.counties[2].merchant_unit) = (1, m as u8);
    }
    k.run_ai_frontier(LORD);
    k
}

/// `FUN_0049F431` (`0x0049F431`, `00490000.c:6725-6734`). Ablation: `clear_out_stores`.
#[test]
fn an_abandoned_countys_stores_leave_for_the_muster_county() {
    let k = abandoned(false);
    let carts: Vec<_> = k.campaign.units.iter().filter(|(_, u)| u.kind == UnitKind::Transport).collect();
    assert_eq!(carts.len(), 1);
    let cart = carts[0].1;
    assert_eq!((cart.owner, cart.cargo_county, cart.troops[0], cart.troops[2]), (LORD, 1, 400, 60));
    assert_eq!((k.counties[2].grain, k.counties[2].herd), (0, 0));
}

/// `00490000.c:6735-6738`: a merchant in the county buys them instead. Ablation: the `merchant_count == 0` test.
#[test]
fn an_abandoned_countys_stores_are_sold_to_a_merchant_who_is_there() {
    let k = abandoned(true);
    assert!(!k.campaign.units.iter().any(|(_, u)| u.kind == UnitKind::Transport));
    assert_eq!((k.counties[2].grain, k.counties[2].herd), (0, 0));
    let price = |g| l2_kingdom::trade::quote(&k.tables, g, 0).sell;
    let paid = 400 * price(l2_kingdom::trade::Good::Grain) + 60 * price(l2_kingdom::trade::Good::Cattle);
    assert_eq!(k.realms[1].gold, paid);
}

/// `Ai_AdvanceArmies` (`0x004A5667`) and `Path_CopyToUnit` (`0x004707BE`) never write `+0x151`: an army that turns
/// aside to meet an enemy still has its target county. Ablation: `dest_county` written in `repath`.
#[test]
fn an_army_that_turns_on_an_enemy_keeps_its_target() {
    let mut k = kingdom();
    let mine = army(&mut k, LORD, 500, (20, 24));
    army(&mut k, ENEMY, 100, (23, 24));
    let u = k.campaign.units.get_mut(mine).unwrap();
    (u.mission, u.dest_county) = (Mission::SEEK_ENEMY, 5);
    k.run_ai_move_armies(LORD);
    let u = k.campaign.units.get(mine).unwrap();
    assert_eq!((u.dest, u.dest_county), (Some((23, 24)), 5));
}

/// B347: `Realm_UpdateTotals` (`0x0049D1E0`) sums the health meters in realm `+0x58`, one byte: 4 x 90 is 104.
/// Ablation: `sum_health` as a wider integer.
#[test]
fn a_realms_mean_health_is_summed_in_one_byte() {
    let mut k = kingdom();
    let counties = k.counties.clone();
    l2_kingdom::ai::update_realm_totals(&mut k.realms[1], &counties[..], 5, LORD, 0, 0, l2_net::Quirks::FAITHFUL);
    assert_eq!(k.realms[1].mean_health, 104 / 4);
}
