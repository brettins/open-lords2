//! B341 and B342 (C355): what a split and a defence sent home leave uncounted.

use super::pair;
use l2_kingdom::battle::{disband_defence, return_to_campaign, Verdict};
use l2_kingdom::divide::{split, SplitBasket, SplitInto};
use l2_kingdom::unit::{TroopType, Unit, UnitKind};
use l2_kingdom::{station, Kingdom, Quirk, Quirks};

fn kingdom(quirks: Quirks) -> Kingdom {
    let mut k = Kingdom::new(1);
    assert!(k.set_county_count(2));
    k.options.quirks = quirks;
    k.campaign.map.county.iter_mut().for_each(|c| *c = 1);
    for id in 1..=2 {
        k.counties[id].owner = id as u8;
        k.counties[id].population = 500;
        k.realms[id].in_play = true;
        k.realms[id].is_human = true;
    }
    k
}

fn army(k: &mut Kingdom, owner: u8, x: u8, men: i32) -> usize {
    let mut u = Unit::new(UnitKind::Army, owner, x, 20);
    (u.men, u.county, u.home_county, u.owner_is_human) = (men, 1, 1, true);
    u.troops[TroopType::Peasant.index()] = men;
    u.name_index = k.campaign.names.pick(owner);
    k.campaign.units.spawn(u).expect("a free slot")
}

fn split_off(k: &mut Kingdom, parent: usize, men: i32) -> usize {
    let mut basket = SplitBasket::seed(k.campaign.units.get(parent).unwrap());
    basket.to_daughter(TroopType::Peasant, men);
    let (difficulty, restore, cost) = (k.options.difficulty, k.restore(), k.campaign.map.cost_map());
    let Kingdom { tables, counties, realms, campaign: c, year, .. } = k;
    split(
        tables, &c.map, &cost, counties, realms, &mut c.units, &mut c.names, &mut c.mercenaries, parent, &basket,
        SplitInto::Field, *year, difficulty, restore,
    )
    .expect("a split")
}

fn wages(k: &Kingdom, unit: usize) -> i32 {
    k.campaign.units.get(unit).unwrap().wages
}

/// #508. Ablation: the `WagesWaitToBeCounted` test in `split`, either way.
#[test]
fn both_halves_of_a_split_are_paid_for_at_once_when_fixed() {
    let (faithful, fixed) = pair(Quirk::WagesWaitToBeCounted);
    for (quirks, halves, total) in [(faithful, (50, 0), 50), (fixed, (25, 25), 50)] {
        let mut k = kingdom(quirks);
        let a = army(&mut k, 1, 20, 203);
        l2_kingdom::unit::refresh_wages(&k.tables, &mut k.campaign.units, &mut k.realms, 1, 0);
        let b = split_off(&mut k, a, 101);
        assert_eq!((wages(&k, a), wages(&k, b)), halves);
        assert_eq!(k.realms[1].wages, total);
    }
}

/// `Army_RecountCountyTroops` (`0x004AD6C0`) skips a garrison. Ablation: the `SplitGarrisonIsNotCounted` test in `split`, either way.
#[test]
fn men_split_off_from_a_garrison_are_counted_at_once_when_fixed() {
    let (faithful, fixed) = pair(Quirk::SplitGarrisonIsNotCounted);
    for (quirks, counted) in [(faithful, 0), (fixed, 101)] {
        let mut k = kingdom(quirks);
        let a = army(&mut k, 1, 20, 203);
        station::restore(&mut k.counties, &mut k.campaign.units, &[(a, 1)]).expect("one garrison");
        split_off(&mut k, a, 101);
        assert_eq!(k.counties[1].friendly_troops, counted);
    }
}

/// #508. Ablation: the `WagesWaitToBeCounted` test in `disband_defence`, either way.
#[test]
fn a_defence_sent_home_leaves_the_wages_and_its_name_free_only_when_fixed() {
    let (faithful, fixed) = pair(Quirk::WagesWaitToBeCounted);
    for (quirks, total, free) in [(faithful, 50, false), (fixed, 25, true)] {
        let mut k = kingdom(quirks);
        army(&mut k, 1, 20, 102);
        let d = army(&mut k, 1, 24, 101);
        k.campaign.units.get_mut(d).unwrap().defence_mark = 1;
        l2_kingdom::unit::refresh_wages(&k.tables, &mut k.campaign.units, &mut k.realms, 1, 0);
        let mut names = k.campaign.names.clone();
        if free {
            names.release(1, k.campaign.units.get(d).unwrap().name_index);
        }
        let restore = k.restore();
        let Kingdom { tables, counties, realms, campaign: c, .. } = &mut k;
        let home = disband_defence(tables, counties, realms, &mut c.units, &mut c.names, &mut c.mercenaries, d, 0, restore);
        assert_eq!((home, k.counties[1].population), (101, 601));
        assert!(k.campaign.units.get(d).is_none());
        assert_eq!(k.realms[1].wages, total);
        assert_eq!(k.campaign.names, names);
    }
}

/// `FUN_004AD426` (`0x004AD426`) in `Battle_ReturnToCampaign` (`0x004AB383`). Ablation: `refresh_all_wages` in `return_to_campaign`.
#[test]
fn the_winner_of_a_battle_pays_only_the_men_he_has_left() {
    let mut k = kingdom(Quirks::FAITHFUL);
    let (a, d) = (army(&mut k, 1, 20, 200), army(&mut k, 2, 24, 200));
    for realm in [1, 2] {
        l2_kingdom::unit::refresh_wages(&k.tables, &mut k.campaign.units, &mut k.realms, realm, 0);
    }
    k.campaign.units.get_mut(a).unwrap().men = 120;
    let restore = k.restore();
    let Kingdom { tables, counties, realms, campaign: c, .. } = &mut k;
    return_to_campaign(
        tables, counties, realms, &mut c.units, &mut c.names, &mut c.mercenaries, Verdict::a_won(a, d), 1, false, false,
        0, &c.map, &mut c.explored, restore,
    );
    assert_eq!((k.realms[1].wages, wages(&k, a), k.realms[2].wages), (30, 30, 0));
}

/// B14, `Wages_PayAll` (`0x004ACBD4`). Ablations: `realm.gold.min(0)` in `industry::pay`; its `5` for `0`.
#[test]
fn a_lord_short_of_the_wages_pays_what_he_has_when_fixed() {
    use l2_kingdom::phase::Pass;
    let season = |k: &mut Kingdom| k.run_pass(Pass::WagesPay, &mut l2_kingdom::report::SeasonReport::new());
    let (faithful, fixed) = pair(Quirk::ShortWageBillIsFree);
    for (quirks, left, stage) in [(faithful, 1, 0), (fixed, 0, 5)] {
        let mut k = kingdom(quirks);
        army(&mut k, 1, 20, 400);
        k.realms[1].gold = 1;
        season(&mut k);
        assert_eq!((k.realms[1].gold, k.realms[1].bankrupt_stage), (left, 1));
        (0..5).for_each(|_| season(&mut k));
        assert_eq!(k.campaign.units.iter().count(), 0, "both disband every army in the sixth season");
        assert_eq!(k.realms[1].bankrupt_stage, stage);
        season(&mut k);
        assert_eq!(k.realms[1].bankrupt_stage, 0, "nothing owed is paid in full");
    }
}
