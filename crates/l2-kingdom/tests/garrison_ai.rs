//! `FUN_004A60B9` (`0x004A60B9`), the AI garrison's mission: every branch that finds the
//! county lost calls `FUN_00437535` (`0x00437535`). C311.

use l2_kingdom::ai_army::Mission;
use l2_kingdom::county::County;
use l2_kingdom::map::{flags, index, terrain, MAP_TILES};
use l2_kingdom::station;
use l2_kingdom::unit::{TroopType, Unit, UnitKind};
use l2_kingdom::units_tick::Encounter;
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
    for realm in 1..=2 {
        k.realms[realm].in_play = true;
        k.realms[realm].lord = realm as u8;
    }
    k
}

fn army(k: &mut Kingdom, owner: u8, at: (u8, u8), men: i32) -> usize {
    let mut u = Unit::new(UnitKind::Army, owner, at.0, at.1);
    u.men = men;
    u.troops[TroopType::Peasant.index()] = men;
    u.county = 1;
    u.home_county = 1;
    u.mission = Mission::GARRISON;
    u.dest_county = 1;
    u.player_driven = true;
    k.campaign.units.spawn(u).expect("a free slot")
}

/// `FUN_00437535`'s `Battle_BeginFromCampaign(unit, +0x19A)` reaches the game as a sortie.
/// Its ablation: the `report.sorties.extend` line in `Kingdom::turn_out`.
#[test]
fn an_ai_garrison_of_a_lost_county_sorties_against_its_besieger() {
    let mut k = kingdom();
    let g = army(&mut k, 1, CASTLE, 150);
    station::restore(&mut k.counties, &mut k.campaign.units, &[(g, 1)]).expect("one garrison");
    k.counties[1].owner = 2;
    let b = army(&mut k, 2, (24, 20), 200);
    k.campaign.units.get_mut(b).expect("the besieger").besieging_county = 1;
    k.campaign.units.get_mut(g).expect("the garrison").besieged_by = b as u8;

    let report = k.run_ai_move_armies(1);

    assert_eq!(report.sorties, vec![Encounter { mover: g, occupant: b, county: 1 }]);
    let u = k.campaign.units.get(g).expect("out in the field");
    assert_eq!((u.garrison_county(), u.besieged_by as usize), (0, b));
    assert_eq!(k.counties[1].garrison_unit(), 0);
}

/// `FUN_004A60B9` turns out an army `County_MakeIndependent` (`0x004AC3C6`) already marched out:
/// it steps once more. [D] C311: without the `+0x1BC = 0` that would empty realm 2's castle.
/// Its ablation: the `step_out` branch in `Kingdom::turn_out`, against the tile assertion.
#[test]
fn an_ai_army_turned_out_by_independence_steps_out_once_more_and_spares_the_new_keep() {
    let mut k = kingdom();
    let g = army(&mut k, 1, CASTLE, 150);
    station::restore(&mut k.counties, &mut k.campaign.units, &[(g, 1)]).expect("one garrison");
    assert_eq!(k.make_county_independent(1), None);
    let out = k.campaign.units.get(g).expect("marched out").tile();
    assert_ne!(out, CASTLE);

    k.counties[1].owner = 2;
    let g2 = army(&mut k, 2, CASTLE, 100);
    station::restore(&mut k.counties, &mut k.campaign.units, &[(g2, 1)]).expect("realm 2's garrison");

    k.run_ai_move_armies(1);

    let u = k.campaign.units.get(g).expect("still in the field");
    assert_ne!(u.tile(), out, "FUN_00437535 found it a free tile again");
    assert_eq!(u.mission, Mission::SEEK_ENEMY);
    assert_eq!(k.counties[1].garrison_unit(), g2);
    assert_eq!(k.campaign.units.get(g2).map(|u| u.garrison_county()), Some(1));
}

/// `Ai_RunMission` (`0x004A57AC`) and `Ai_AdvanceArmies` (`0x004A5667`) have no garrison test: a
/// garrison whose `+0x1A` is not 5 (an imported one; `Army_GarrisonApply` writes 5) is rewritten
/// to 2 and from then on aimed like a field army [V]. A path that gives it is what
/// `save::link_check` stops `l2_game::saves` writing (C311). Its ablation: a garrison skip in
/// `run_ai_move_armies`.
#[test]
fn an_ai_garrison_with_another_mission_is_dispatched_like_a_field_army() {
    let mut k = kingdom();
    let g = army(&mut k, 1, CASTLE, 150);
    station::restore(&mut k.counties, &mut k.campaign.units, &[(g, 1)]).expect("one garrison");
    k.campaign.units.get_mut(g).expect("the garrison").mission = 0;

    k.run_ai_move_armies(1);

    let u = k.campaign.units.get(g).expect("the garrison");
    assert_eq!((u.mission, u.garrison_county()), (Mission::SEEK_ENEMY, 1));
}

/// `Ai_MissionJoinGarrison` (`0x004A6270`) with no castle to join calls `Army_Disband`
/// (`0x00438681`), which takes the county stood in when home is lost, whoever owns it [V] #463.
/// Its ablation: `disband_county(..)?` in place of `receiving_county` in `divide::disband`.
#[test]
fn an_ai_army_with_no_castle_and_no_county_of_its_own_disbands_where_it_stands() {
    for holder in [0, 2] {
        let mut k = kingdom();
        k.counties[1].owner = 2;
        k.counties[2].owner = holder;
        k.counties[2].population = 500;
        let a = army(&mut k, 1, (30, 30), 150);
        let u = k.campaign.units.get_mut(a).expect("the army");
        u.mission = Mission::JOIN_GARRISON;
        u.county = 2;

        let report = k.run_ai_move_armies(1);

        assert_eq!(report.disbanded, vec![a]);
        assert!(k.campaign.units.get(a).is_none(), "off the map");
        assert_eq!((k.counties[1].population, k.counties[2].population), (2_000, 650));
    }
}
