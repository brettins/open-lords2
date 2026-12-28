use super::*;
use l2_kingdom::conquest::{reach_castle_building, CastleArrival, Restore};
use l2_kingdom::map::{flags, index, terrain, MAP_TILES};
use l2_kingdom::station;
use l2_kingdom::unit::{TroopType, Unit, UnitKind};

const CASTLE: (u8, u8) = (20, 20);

fn army(k: &mut Kingdom, owner: u8, at: (u8, u8), men: i32) -> usize {
    let mut u = Unit::new(UnitKind::Army, owner, at.0, at.1);
    u.men = men;
    u.troops[TroopType::Peasant.index()] = men;
    u.county = 1;
    u.home_county = 1;
    k.campaign.units.spawn(u).expect("a free slot")
}

/// A garrison of 50 in a county-1 castle, an enemy at its gate when `besieged`, and a lord's army of 40
/// stepping in: (arrival, garrison, army, kingdom).
fn arrive(quirks: Quirks, besieged: bool) -> (CastleArrival, usize, usize, Kingdom) {
    let mut k = Kingdom::new(1);
    assert!(k.set_county_count(2));
    for i in 0..MAP_TILES {
        k.campaign.map.county[i] = 1;
    }
    let i = index(CASTLE.0, CASTLE.1);
    k.campaign.map.flags[i] |= flags::SETTLEMENT;
    k.campaign.map.terrain[i] = terrain::CASTLE_PLOT + 1;
    k.counties[1].owner = 1;
    k.counties[1].castle_type = 2;
    k.counties[1].anchor_x = 20;
    k.counties[1].anchor_y = 24;
    k.realms[1].in_play = true;
    k.realms[2].in_play = true;
    let g = army(&mut k, 1, CASTLE, 50);
    station::restore(&mut k.counties, &mut k.campaign.units, &[(g, 1)]).expect("one garrison");
    if besieged {
        let enemy = army(&mut k, 2, (22, 20), 100);
        k.campaign.units.get_mut(g).expect("the garrison").besieged_by = enemy as u8;
    }
    let a = army(&mut k, 1, (21, 20), 40);
    let Kingdom { tables, counties, realms, campaign, season, .. } = &mut k;
    let arrival = reach_castle_building(
        tables, &campaign.map, counties, realms, &mut campaign.units, &mut campaign.names,
        &mut campaign.mercenaries, a, 1, *season, 0, Restore { quirks, ..Restore::NEUTRAL },
    );
    (arrival, g, a, k)
}

/// `Army_GarrisonApply` (`0x004A79A3`) tests only room, so an army walks into a besieged castle; fixed, it is
/// turned away as a full one does. Ablation: the `is_fixed` clause in `reach_castle_building`.
#[test]
fn an_army_reaches_a_besieged_garrison_only_unless_fixed() {
    let (faithful, fixed) = pair(Quirk::BesiegedCastleTakesArmies);
    let (arrival, g, a, k) = arrive(faithful, true);
    assert_eq!(arrival, CastleArrival::Garrisoned(g), "reproduced");
    assert_eq!(k.campaign.units.get(g).map(|u| u.men), Some(90));
    assert!(k.campaign.units.get(a).is_none(), "the army merged");

    let (arrival, g, a, k) = arrive(fixed, true);
    assert_eq!(arrival, CastleArrival::GarrisonFull, "fixed");
    assert_eq!(k.campaign.units.get(g).map(|u| u.men), Some(50));
    let u = k.campaign.units.get(a).expect("the army stays outside");
    assert_eq!((u.mission, u.moving, u.tile()), (l2_kingdom::ai_army::Mission::SEEK_ENEMY, false, (21, 20)));
}

/// Fixed or not, a castle nobody besieges takes its own army. Ablation: the `garrison_is_besieged` clause in `reach_castle_building`.
#[test]
fn fixed_still_lets_an_army_into_a_castle_nobody_besieges() {
    let (_, fixed) = pair(Quirk::BesiegedCastleTakesArmies);
    let (arrival, g, ..) = arrive(fixed, false);
    assert_eq!(arrival, CastleArrival::Garrisoned(g));
}

/// The issue calls it the host's choice online: not in `Quirk::fixed_online`.
#[test]
fn a_network_game_leaves_it_to_the_host() {
    assert!(!Quirk::BesiegedCastleTakesArmies.fixed_online());
}
