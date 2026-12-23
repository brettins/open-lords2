#![allow(unused_imports)]
use super::*;
use super::mercenaries::*;
use super::mines::*;
use super::conquest_part::*;
use super::persistence::*;
use l2_kingdom::conquest;
use l2_kingdom::county::MAX_COUNTIES;
use l2_kingdom::map::{flags, CampaignMap, MAP_DIM, MAP_TILES};
use l2_kingdom::movement::Routing;
use l2_kingdom::phase::Pass;
use l2_kingdom::report::Message;
use l2_kingdom::unit::{Unit, UnitKind, Units};
use l2_kingdom::{Kingdom, MercenaryBands, Options, TroopType};


#[test]
fn a_starving_army_warns_then_deserts_three_times_then_dies() {
    let mut k = kingdom();
    k.options = Options { difficulty: 0, advanced_farming: false, armies_eat: true, ..Options::default() };
    k.counties[1].herd = 0;
    k.counties[1].grain = 0;
    k.counties[1].herd_available = 0;
    k.counties[1].grain_available = 0;
    let id = army(&mut k, 1, 1, 700, 5, 5);
    for t in 0..7 {
        k.campaign.units.get_mut(id).unwrap().troops[t] = 100;
    }

    let mut seen = Vec::new();
    let mut men = Vec::new();
    for _ in 0..5 {
        let mut report = l2_kingdom::report::SeasonReport::new();
        k.run_pass(Pass::WagesPay, &mut report);
        k.counties[1].herd = 0;
        k.counties[1].grain = 0;
        seen.push(
            report
                .messages
                .iter()
                .filter_map(|m| match m {
                    Message::ArmyStarving { stage, .. } => Some(*stage),
                    _ => None,
                })
                .collect::<Vec<_>>(),
        );
        men.push(k.campaign.units.get(id).map(|u| u.men));
    }

    assert_eq!(seen, vec![vec![1], vec![2], vec![3], vec![4], vec![5]]);
    assert_eq!(men[0], Some(700), "the first season only warns");
    assert_eq!(men[1], Some(630));
    assert_eq!(men[2], Some(567));
    assert_eq!(men[3], Some(511));
    assert_eq!(men[4], None, "the fifth season destroys it");
    assert_eq!(k.realms[1].wages, 0, "and the bill goes with it");
}

/// `Army_Starve` (`0x004ACE5E`) ends a starved army with `Army_Destroy` (`0x004AA039`), whose
/// besieger branch clears the garrison's `+0x19A` at once, C311. Its ablation: `destroy` in
/// `starve` replaced by `units.remove(id)`.
#[test]
fn a_besieger_that_starves_to_death_frees_the_garrison_it_held() {
    let mut k = kingdom();
    k.options = Options { difficulty: 0, advanced_farming: false, armies_eat: true, ..Options::default() };
    k.counties[2].owner = 2;
    let g = army(&mut k, 2, 2, 50, 40, 5);
    l2_kingdom::station::restore(&mut k.counties, &mut k.campaign.units, &[(g, 2)]).unwrap();
    let b = army(&mut k, 1, 1, 700, 5, 5);
    k.campaign.units.get_mut(b).unwrap().besieging_county = 2;
    k.campaign.units.get_mut(g).unwrap().besieged_by = b as u8;
    for _ in 0..5 {
        (k.counties[1].herd, k.counties[1].grain) = (0, 0);
        (k.counties[1].herd_available, k.counties[1].grain_available) = (0, 0);
        k.run_pass(Pass::WagesPay, &mut l2_kingdom::report::SeasonReport::new());
    }
    assert!(k.campaign.units.get(b).is_none(), "the fifth season destroys it");
    assert_eq!(k.campaign.units.get(g).map(|u| u.besieged_by), Some(0));
}

#[test]
fn a_garrisoned_army_is_fed_by_the_castle() {
    let mut k = kingdom();
    k.options.armies_eat = true;
    k.counties[1].herd = 0;
    k.counties[1].grain = 0;
    let id = army(&mut k, 1, 1, 400, 5, 5);
    l2_kingdom::station::restore(&mut k.counties, &mut k.campaign.units, &[(id, 1)]).unwrap();

    for _ in 0..8 {
        let mut report = l2_kingdom::report::SeasonReport::new();
        k.run_pass(Pass::WagesPay, &mut report);
        assert!(report.messages.iter().all(|m| !matches!(m, Message::ArmyStarving { .. })));
    }
    assert_eq!(k.campaign.units.get(id).unwrap().men, 400);
    assert_eq!(k.campaign.units.get(id).unwrap().starvation, 0);
}

#[test]
fn with_foraging_off_nothing_starves_at_all() {
    let mut k = kingdom();
    k.options.armies_eat = false;
    k.counties[1].herd = 0;
    k.counties[1].grain = 0;
    let id = army(&mut k, 1, 1, 900, 5, 5);
    k.campaign.units.get_mut(id).unwrap().starvation = 3;

    let mut report = l2_kingdom::report::SeasonReport::new();
    k.run_pass(Pass::WagesPay, &mut report);
    assert_eq!(k.campaign.units.get(id).unwrap().starvation, 0);
    assert_eq!(k.campaign.units.get(id).unwrap().men, 900);
}

/// **The garrison is added after the level has scaled the population, not
/// through it.** `Ration_Apply` (`0x0044DF5F`):
/// `local_2c = DivCeil(iVar6, g_rationTable[l]); local_2c = DAT_004d673c[l] *
/// local_2c; if (g_optArmiesEat == 1) local_2c = local_2c + iVar2;` — `iVar6`
/// is `population` on its own and `iVar2` is `+0x19C + +0x198`. So 300 men
/// cost the same `DivCeil(300, 6)` sacks whatever the county is eating.
///
/// *Ablation*: put the troops through `requirement` — the pre-2026-09-17
/// `requirement(t, people_to_feed(county, armies_eat), level)` — and Triple
/// charges 150 sacks for the same 300 men.
#[test]
fn an_armys_food_cost_is_flat_across_the_countys_ration_level() {
    let eaten = |level: i32, troops: i32| {
        let mut k = kingdom();
        k.options.armies_eat = true;
        k.counties[1].ration_wanted = level;
        k.counties[1].friendly_troops = troops;
        k.counties[1].herd = 0;
        k.counties[1].grain = 10_000;
        k.counties[1].ration_split = 0; // all grain, so the answer is in sacks
        let mut report = l2_kingdom::report::SeasonReport::new();
        k.run_pass(Pass::RationApply, &mut report);
        k.counties[1].grain_eaten
    };

    let normal_alone = eaten(3, 0);
    let normal_with = eaten(3, 300);
    let triple_alone = eaten(5, 0);
    let triple_with = eaten(5, 300);

    let normal_cost = normal_with - normal_alone;
    let triple_cost = triple_with - triple_alone;
    assert_eq!(normal_cost, 50, "DivCeil(300, g_foodPerSack) sacks for the 300 men");
    assert_eq!(
        triple_cost, normal_cost,
        "the same men cost the same at Triple ({normal_cost} -> {triple_cost})"
    );
    assert!(triple_alone > normal_alone, "only the townsfolk's share scales");
}

#[test]
fn an_occupying_army_eats_the_countys_food() {
    let mut k = kingdom();
    k.options.armies_eat = true;
    k.counties[1].ration_split = 0;
    k.counties[1].herd = 0;
    k.counties[1].grain = 10_000;

    let mut report = l2_kingdom::report::SeasonReport::new();
    k.run_pass(Pass::RationApply, &mut report);
    let alone = k.counties[1].grain_eaten;

    let mut k = kingdom();
    k.options.armies_eat = true;
    k.counties[1].ration_split = 0;
    k.counties[1].herd = 0;
    k.counties[1].grain = 10_000;
    k.counties[1].enemy_troops = 400;
    let mut report = l2_kingdom::report::SeasonReport::new();
    k.run_pass(Pass::RationApply, &mut report);
    assert!(k.counties[1].grain_eaten > alone, "the invader is fed by the invaded");
}

#[test]
fn marching_an_army_across_a_border_moves_which_county_feeds_it() {
    let mut k = kingdom();
    let id = army(&mut k, 1, 1, 300, 30, 10);
    let realms = k.realms.clone();
    k.campaign.units.recount_county_troops(&mut k.counties, &realms);
    assert_eq!(k.counties[1].friendly_troops, 300);
    assert_eq!(k.counties[2].enemy_troops, 0);

    l2_kingdom::movement::order_move(&k.campaign.map, &mut k.campaign.units, id, (33, 10), Routing::Direct);
    let Kingdom { campaign, counties, realms, .. } = &mut k;
    let realms_snapshot = realms.clone();
    l2_kingdom::movement::march(&mut campaign.map, counties, &realms_snapshot, &mut campaign.units, id);
    assert_eq!(k.campaign.units.get(id).unwrap().county, 2);

    let realms = k.realms.clone();
    k.campaign.units.recount_county_troops(&mut k.counties, &realms);
    assert_eq!(k.counties[1].friendly_troops, 0);
    assert_eq!(k.counties[2].friendly_troops, 300, "an unallied army in an unowned county is friendly, #159");
    assert_eq!(k.counties[2].enemy_troops, 0);
}


/// Issue #295. Ablation: the fifth-season `destroy(…)` in `unit::starve`.
#[test]
fn a_starved_armys_band_is_free_to_hire_again() {
    let mut k = kingdom();
    k.options.armies_eat = true;
    k.counties[1].herd = 0;
    k.counties[1].grain = 0;
    k.counties[1].herd_available = 0;
    k.counties[1].grain_available = 0;
    let id = army(&mut k, 1, 1, 700, 5, 5);
    let band = 1;
    let Kingdom { counties, realms, campaign, .. } = &mut k;
    assert!(campaign.mercenaries.hire(&mut campaign.units, counties, realms, id, band));
    k.campaign.units.get_mut(id).unwrap().starvation = 4;

    let mut report = l2_kingdom::report::SeasonReport::new();
    k.run_pass(Pass::WagesPay, &mut report);
    assert!(k.campaign.units.get(id).is_none(), "the fifth season destroys it");
    assert_eq!(k.campaign.mercenaries.get(band).unwrap().hired_by, 0);

    let walk = k.campaign.mercenaries.get(band).unwrap().next_county;
    let Kingdom { counties, campaign, options, .. } = &mut k;
    campaign.mercenaries.advance(counties, 2, options.quirks);
    assert_ne!(campaign.mercenaries.get(band).unwrap().next_county, walk, "and it walks on");
}
