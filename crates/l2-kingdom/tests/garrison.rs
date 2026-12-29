//! | the original | what it does |
//! |---|---|
//! | `Army_SplitConfirm` `0x00437AFB` | the castle split: no minimum, capped by the room left |
//! | `Army_Split` `0x00437FD7` | the daughter is given the castle tile and a path, not five moves |
//! | `Unit_ReachCastleBuilding` `0x004686A0` | she arrives: your county, so `Army_Garrison` |
//! | `Army_GarrisonApply` `0x004A79A3` | the links, the teleport and the five moves |
//!
//! **The parent is an obstacle** with the
//! castle beyond the daughter's spawn tile: a route that crosses the tile the
//! parent is on stops dead there, `try_enter`'s `Occupied` arm. The original
//! asks *"Combine armies?"* (`L2.eng` 10/5) instead. Not this file's subject,
//! and noted because a parent standing between the daughter and the castle
//! makes the split look broken.

use l2_kingdom::conquest::LeftCastle;
use l2_kingdom::station;
use l2_kingdom::county::County;
use l2_kingdom::divide::{split, SplitBasket, SplitInto};
use l2_kingdom::map::{flags, index, terrain, MAP_TILES};
use l2_kingdom::unit::{TroopType, Unit, UnitKind};
use l2_kingdom::Kingdom;

const CASTLE: (u8, u8) = (20, 20);

fn kingdom() -> Kingdom {
    let mut k = Kingdom::new(1);
    assert!(k.set_county_count(2));
    for i in 0..MAP_TILES {
        k.campaign.map.county[i] = 1;
    }
    let i = index(CASTLE.0, CASTLE.1);
    k.campaign.map.flags[i] |= flags::SETTLEMENT;
    k.campaign.map.terrain[i] = terrain::CASTLE_PLOT + 1;
    let c: &mut County = &mut k.counties[1];
    c.owner = 1;
    c.castle_type = 1;
    c.anchor_x = 20;
    c.anchor_y = 24;
    c.population = 2_000;
    c.happiness = 100;
    k.realms[1].in_play = true;
    k.realms[1].is_human = true;
    k
}

fn army(k: &mut Kingdom, at: (u8, u8), men: i32) -> usize {
    let mut u = Unit::new(UnitKind::Army, 1, at.0, at.1);
    u.men = men;
    u.troops[TroopType::Peasant.index()] = men;
    u.county = 1;
    u.home_county = 1;
    u.owner_is_human = true;
    // Army_Create's Unit_LinkToTile 0x0046EDDF on an empty tile: playerDriven = 1.
    u.player_driven = true;
    k.campaign.units.spawn(u).expect("a free slot")
}

fn until_still(k: &mut Kingdom) {
    for _ in 0..2_000 {
        if !k.units_moving(UnitKind::Army) {
            return;
        }
        k.tick_units();
    }
    panic!("the march never finished");
}

/// `Army_Split` (`0x00437FD7`) gives the daughter the castle tile and a path
/// where the plain split charges five moves; `Unit_ReachCastleBuilding`
/// (`0x004686A0`) meets her there and, the county being her owner's, hands her
/// to `Army_GarrisonApply` (`0x004A79A3`), which is what writes county `+0x1BC`
/// and unit `+0x198`.
#[test]
fn a_split_into_a_castle_becomes_the_garrison() {
    let mut k = kingdom();
    let parent = army(&mut k, (26, 26), 300);
    let mut basket = SplitBasket::seed(k.campaign.units.get(parent).expect("the parent"));
    assert_eq!(basket.to_daughter(TroopType::Peasant, 100), 100);

    let Kingdom { tables, counties, realms, campaign, year, .. } = &mut k;
    let daughter = split(
        tables,
        &campaign.map,
        &campaign.map.cost_map(),
        counties,
        realms,
        &mut campaign.units,
        &mut campaign.names,
        &mut campaign.mercenaries,
        parent,
        &basket,
        SplitInto::Castle { county: 1, tile: CASTLE },
        *year,
        0,
        l2_kingdom::conquest::Restore::NEUTRAL,
    )
    .expect("the castle has room for a hundred");

    assert_eq!(k.counties[1].garrison_unit(), 0, "she has not arrived yet");
    assert!(k.campaign.units.get(daughter).expect("the daughter").moving);
    until_still(&mut k);

    assert_eq!(k.counties[1].garrison_unit(), daughter, "the castle took her in");
    let d = k.campaign.units.get(daughter).expect("the garrison");
    assert_eq!(d.garrison_county(), 1, "unit +0x198");
    assert_eq!(d.men, 100, "the men that left the parent");
    assert_eq!(d.tile(), CASTLE, "teleported onto county +0x74/+0x75");
    assert_eq!(d.moves_used, 17, "twelve walked and the garrison's five");
    assert_eq!(k.campaign.units.get(parent).expect("the parent").men, 200, "the count moved");
}

/// **No minimum on a castle split** — `Army_SplitConfirm` (`0x00437AFB`) tests
/// 50 a side only with no destination county, which is the shipped Readme's
/// *"When splitting into castles, you may split off less than 50 men."*
#[test]
fn a_castle_split_may_be_under_fifty_men() {
    let mut k = kingdom();
    let parent = army(&mut k, (26, 26), 300);
    let mut basket = SplitBasket::seed(k.campaign.units.get(parent).expect("the parent"));
    assert_eq!(basket.to_daughter(TroopType::Peasant, 20), 20);

    let Kingdom { tables, counties, realms, campaign, year, .. } = &mut k;
    let daughter = split(
        tables,
        &campaign.map,
        &campaign.map.cost_map(),
        counties,
        realms,
        &mut campaign.units,
        &mut campaign.names,
        &mut campaign.mercenaries,
        parent,
        &basket,
        SplitInto::Castle { county: 1, tile: CASTLE },
        *year,
        0,
        l2_kingdom::conquest::Restore::NEUTRAL,
    )
    .expect("twenty men may garrison");
    until_still(&mut k);
    assert_eq!(k.counties[1].garrison_unit(), daughter);
    assert_eq!(k.campaign.units.get(daughter).expect("the garrison").men, 20);
}

/// **A garrison ordered out of its castle** — `Army_LeaveCastle` (`0x004374C4`)
/// and its body `FUN_00437535`: a free tile from `Map_FindFreeTileNear`
/// (`0x0046733C`), both links cleared, **no moves charged** and no order given.
#[test]
fn a_garrison_marches_out_onto_a_free_tile_and_pays_nothing() {
    let mut k = kingdom();
    let g = army(&mut k, CASTLE, 150);
    k.campaign.units.get_mut(g).expect("the garrison").moves_used = 0;
    station::restore(&mut k.counties, &mut k.campaign.units, &[(g, 1)]).expect("one garrison");

    let out = k.leave_castle(station::garrison(&k.campaign.units, g).expect("a garrison"));

    let LeftCastle::Marched { tile, sortie } = out else { panic!("she marched: {out:?}") };
    assert_eq!(sortie, None, "nobody was besieging");
    assert_ne!(tile, CASTLE, "off the castle tile");
    assert_eq!(k.counties[1].garrison_unit(), 0, "county +0x1BC cleared");
    let u = k.campaign.units.get(g).expect("standing in the open");
    assert_eq!(u.garrison_county(), 0, "unit +0x198 cleared");
    assert_eq!(u.tile(), tile);
    assert_eq!(u.men, 150, "the men came out with her");
    assert_eq!(u.moves_used, 0, "the way out is free; only the way in costs five");
    assert_eq!(u.move_allowance - u.moves_used, 15, "and she can march this season");
}

/// **A besieged garrison's sortie names its besieger.** `FUN_00437535` hands
/// `besiegedBy` to `Battle_BeginFromCampaign` and leaves the link standing.
#[test]
fn a_besieged_garrison_leaves_carrying_its_besieger() {
    let mut k = kingdom();
    let g = army(&mut k, CASTLE, 150);
    let besieger = army(&mut k, (24, 20), 200);
    k.campaign.units.get_mut(g).expect("the garrison").besieged_by = besieger as u8;
    station::restore(&mut k.counties, &mut k.campaign.units, &[(g, 1)]).expect("one garrison");
    k.campaign.units.get_mut(besieger).expect("the besieger").besieging_county = 1;

    let out = k.leave_castle(station::garrison(&k.campaign.units, g).expect("a garrison"));
    assert!(matches!(out, LeftCastle::Marched { sortie: Some(b), .. } if b == besieger));
    assert_eq!(
        k.campaign.units.get(g).expect("the garrison").besieged_by as usize,
        besieger,
        "the siege link survives the step out"
    );
}

#[test]
fn a_garrison_with_nowhere_to_stand_is_destroyed() {
    let mut k = kingdom();
    let g = army(&mut k, CASTLE, 150);
    station::restore(&mut k.counties, &mut k.campaign.units, &[(g, 1)]).expect("one garrison");
    for i in 0..MAP_TILES {
        k.campaign.map.county[i] = 0;
        k.campaign.map.flags[i] |= flags::NO_COUNTY;
    }

    let out = k.leave_castle(station::garrison(&k.campaign.units, g).expect("a garrison"));
    assert_eq!(out, LeftCastle::Destroyed);
    assert!(k.campaign.units.get(g).is_none(), "Army_Destroy");
    assert_eq!(k.counties[1].garrison_unit(), 0);
}

/// **#59: an AI garrison stays in.** `Army_GarrisonApply` (`0x004A79A3`) writes unit `+0x1A = 5`,
/// so `Ai_RunMission` hands the garrison to `Ai_MissionGarrisoned` (`0x004A60B9`), which returns 0
/// in its own county and `Ai_AdvanceArmies` (`0x004A5667`) paths nobody. Ablation: the
/// `u.mission = crate::ai_army::Mission::GARRISON;` line in `station::enter`.
#[test]
fn an_ai_garrison_is_not_marched_out_by_its_own_lord() {
    let mut k = kingdom();
    k.realms[1].is_human = false;
    k.realms[1].lord = 1;
    let a = army(&mut k, (21, 20), 150);
    {
        let u = k.campaign.units.get_mut(a).expect("the army");
        u.owner_is_human = false;
        u.mission = l2_kingdom::ai_army::Mission::SEEK_ENEMY;
    }
    // Inside SEEK_ENEMY_RADIUS: the target Ai_MissionSeekEnemy would march a mission-2 garrison at.
    let enemy = army(&mut k, (24, 20), 100);
    k.campaign.units.get_mut(enemy).expect("the enemy").owner = 2;
    k.realms[2].in_play = true;
    let Kingdom { tables, counties, realms, campaign, season, .. } = &mut k;
    let arrival = l2_kingdom::conquest::reach_castle_building(
        tables,
        &campaign.map,
        counties,
        realms,
        &mut campaign.units,
        &mut campaign.names,
        &mut campaign.mercenaries,
        a,
        1,
        *season,
        0,
        l2_kingdom::conquest::Restore::NEUTRAL,
    );
    assert_eq!(arrival, l2_kingdom::conquest::CastleArrival::Garrisoned(a));
    assert_eq!(k.campaign.units.get(a).expect("the garrison").mission, 5, "unit +0x1A");

    let report = k.run_ai_move_armies(1);
    assert!(report.marching.is_empty(), "the lord marched his garrison out: {report:?}");
    assert_eq!(k.counties[1].garrison_unit(), a);
    assert_eq!(k.campaign.units.get(a).expect("the garrison").tile(), CASTLE);
}

/// `Army_GarrisonApply` (`0x004A79A3`) hands a second band to `Army_Combine` (`0x004AA181`), which
/// posts `L2.eng` 167 and merges nothing; the arrival stays outside. C311. Its ablation: the
/// `TwoMercenaryBands` letter in `tick.rs`'s castle-building arm.
#[test]
fn an_army_with_a_band_is_turned_away_from_a_garrison_with_one_and_told_why() {
    let band = l2_kingdom::unit::Mercenaries { band: 3, troop: TroopType::Pikeman, men: 20 };
    let mut k = kingdom();
    let g = army(&mut k, CASTLE, 50);
    k.campaign.units.get_mut(g).expect("the garrison").mercenaries = Some(band);
    station::restore(&mut k.counties, &mut k.campaign.units, &[(g, 1)]).expect("one garrison");
    let a = army(&mut k, (24, 20), 40);
    k.campaign.units.get_mut(a).expect("the arrival").mercenaries = Some(band);
    let map = k.campaign.map.clone();
    l2_kingdom::movement::order_move(&map, &mut k.campaign.units, a, CASTLE, l2_kingdom::Routing::Direct)
        .expect("a path to the castle");
    let mut posted = Vec::new();
    for _ in 0..2_000 {
        if !k.units_moving(UnitKind::Army) {
            break;
        }
        posted.extend(k.tick_units().posted);
    }
    let told = l2_kingdom::units_tick::Posted::Letter(l2_kingdom::diplomacy::Letter::system(1, 167));
    assert!(posted.contains(&told), "{posted:?}");
    assert_eq!(k.counties[1].garrison_unit(), g);
    assert_eq!(k.campaign.units.get(g).map(|u| u.men), Some(50), "nothing merged");
    assert_eq!(k.campaign.units.get(a).map(|u| u.garrison_county()), Some(0));
}
