#![allow(unused_imports)]
use super::*;
use super::starvation::*;
use super::mercenaries::*;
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
fn a_trampled_mine_is_dead_for_three_seasons_and_then_reopens() {
    let mut k = kingdom();
    k.counties[2].owner = 2;
    k.realms[2].in_play = true;
    k.campaign.map.set_flags(40, 10, flags::SETTLEMENT);
    k.campaign.map.set_terrain(40, 10, 1); // an iron site
    k.counties[2].industry[1].efficiency = 80;

    let id = army(&mut k, 1, 2, 300, 39, 10);
    k.campaign.units.get_mut(id).unwrap().path = vec![(40, 10)];

    let Kingdom { campaign, counties, realms, .. } = &mut k;
    let realms_snapshot = realms.clone();
    let step = l2_kingdom::movement::step(&mut campaign.map, counties, &realms_snapshot, &mut campaign.units, id)
        .expect("a step to take");
    assert_eq!(step.site_ruined, Some((2, 1)));
    assert_eq!(k.counties[2].industry[1].disabled_seasons, 3);
    assert_eq!(k.counties[2].industry[1].efficiency, 0);

    assert_eq!(k.campaign.map.cost_map().at(40, 10), 0);

    let mut left = Vec::new();
    for _ in 0..4 {
        k.advance_season();
        left.push(k.counties[2].industry[1].disabled_seasons);
    }
    assert_eq!(left, vec![2, 1, 0, 0], "three seasons, then it is back");
    assert!(k.counties[2].industry[1].enabled);
}

/// `Industry_Produce` (`0x0044EA92`) calls `Industry_UpdateSiteTile` (`0x0044EDC2`) the season the
/// count ends, 00440000.c:9607-9613 [V]. #509. Ablation: the `*f =` line in `update_industry_site`.
#[test]
fn a_reopened_mine_loses_its_wrecked_frame() {
    let mut k = kingdom();
    k.counties[2].owner = 2;
    k.realms[2].in_play = true;
    k.campaign.map.frame = vec![0x7F; MAP_TILES];
    k.campaign.map.set_flags(40, 10, flags::SETTLEMENT);
    k.campaign.map.set_terrain(40, 10, 2);
    let id = army(&mut k, 1, 2, 300, 39, 10);
    k.campaign.units.get_mut(id).unwrap().path = vec![(40, 10)];
    let Kingdom { campaign, counties, realms, .. } = &mut k;
    l2_kingdom::movement::step(&mut campaign.map, counties, &*realms, &mut campaign.units, id).expect("a step to take");

    let t = l2_kingdom::map::index(40, 10);
    let mut seen = vec![k.campaign.map.frame[t]];
    for _ in 0..3 {
        k.advance_season();
        seen.push(k.campaign.map.frame[t]);
    }
    assert_eq!(seen, vec![0x2E, 0x2E, 0x2E, 0x1E]);
}

/// `Industry_UpdateSiteTile` (`0x0044EDC2`), 00440000.c:9657-9670 [V]. Ablation: the
/// `record.output < 1` test, or the `*f =` line, in `update_industry_site`.
#[test]
fn a_site_with_no_output_takes_its_idle_frame_and_a_producing_one_keeps_its_own() {
    use l2_kingdom::tables::Commodity::{Iron, Stone, Weapons, Wood};
    for (c, content, idle) in [(Iron, 1, 0x1E), (Stone, 4, 0x00), (Weapons, 7, 0x0A), (Wood, 10, 0x14)] {
        for (output, frame) in [(0, idle), (1, 0x7F)] {
            let mut k = kingdom();
            k.campaign.map.frame = vec![0x7F; MAP_TILES];
            k.campaign.map.set_flags(40, 10, flags::SETTLEMENT);
            k.campaign.map.set_terrain(40, 10, content);
            k.counties[2].industry[c.index()].output = output;
            k.update_industry_site(2, c);
            let mut want = vec![0x7F; MAP_TILES];
            want[l2_kingdom::map::index(40, 10)] = frame;
            assert_eq!(k.campaign.map.frame, want, "{c:?}, output {output}");
        }
    }
}

/// `Industry_Produce` (`0x0044EA92`), 00440000.c:9606-9615 [V]: no owner test on the count.
/// Ablation: an `owner != 0` guard round `produce_with_share` in `Kingdom::industry`.
#[test]
fn a_neutral_countys_wrecked_mine_is_repaired_like_any_other() {
    let mut k = kingdom();
    assert_eq!(k.counties[2].owner, 0);
    k.counties[2].industry[1].disabled_seasons = 3;
    let mut left = Vec::new();
    for _ in 0..4 {
        k.advance_season();
        left.push(k.counties[2].industry[1].disabled_seasons);
    }
    assert_eq!(left, vec![2, 1, 0, 0]);
}

#[test]
fn an_army_cannot_shut_down_its_own_realms_mine() {
    let mut k = kingdom();
    k.counties[2].owner = 1;
    k.campaign.map.set_flags(40, 10, flags::SETTLEMENT);
    k.campaign.map.set_terrain(40, 10, 1);

    let id = army(&mut k, 1, 2, 300, 39, 10);
    k.campaign.units.get_mut(id).unwrap().path = vec![(40, 10)];
    let Kingdom { campaign, counties, realms, .. } = &mut k;
    let realms_snapshot = realms.clone();
    let step = l2_kingdom::movement::step(&mut campaign.map, counties, &realms_snapshot, &mut campaign.units, id)
        .expect("a step to take");
    assert_eq!(step.site_ruined, None);
    assert_eq!(step.charged, 0);
    assert_eq!(k.counties[2].industry[1].disabled_seasons, 0);
}

