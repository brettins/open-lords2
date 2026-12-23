use super::engine::*;
use super::types::*;
use crate::game::Game;
use l2_kingdom::map::CampaignMap;
use l2_kingdom::phase::Phase;
use l2_kingdom::unit::{TroopType, Unit, UnitKind};

const KEEP: (u8, u8) = (20, 20);

fn army(g: &mut Game, owner: u8, county: u8, men: i32, at: (u8, u8)) -> usize {
    let mut u = Unit::new(UnitKind::Army, owner, at.0, at.1);
    u.men = men;
    u.troops[TroopType::Peasant.index()] = men;
    u.county = county;
    u.home_county = county;
    let id = g.kingdom.campaign.units.spawn(u).expect("a free slot");
    l2_kingdom::movement::link_to_tile(&mut g.kingdom.campaign.units, id);
    id
}

/// Realm 2 holds counties 1, 3, 5, 6 of a chain, so county 1 secedes at the season's end; its garrison is besieged by realm 3.
fn world() -> (Game, usize, usize) {
    let mut g = Game::new(0x5EA5);
    g.kingdom.set_county_count(6);
    l2_testkit::chain_neighbours!(g.kingdom);
    for id in 1..=6usize {
        let c = &mut g.kingdom.counties[id];
        c.population = if id >= 5 { 900 } else { 200 };
        c.happiness = 70;
        c.grain = 60_000;
        c.owner = if id == 2 || id == 4 { 3 } else { 2 };
    }
    for realm in 2..=4usize {
        let r = &mut g.kingdom.realms[realm];
        (r.in_play, r.strength, r.gold) = (true, 3, 5_000);
    }
    l2_kingdom::conquest::recount_realm_counties(&g.kingdom.counties, &mut g.kingdom.realms);
    g.kingdom.season_next = 2;
    let mut map = CampaignMap::empty();
    map.county.fill(1);
    g.kingdom.campaign.map = map;
    g.kingdom.counties[1].castle_type = 2;
    let garrison = army(&mut g, 2, 1, 50, KEEP);
    l2_kingdom::station::restore(&mut g.kingdom.counties, &mut g.kingdom.campaign.units, &[(garrison, 1)]).unwrap();
    let besieger = army(&mut g, 3, 2, 400, (KEEP.0 + 1, KEEP.1));
    let b = g.kingdom.campaign.units.get_mut(besieger).unwrap();
    (b.besieging_county, b.siege_seasons_left) = (1, 9);
    g.kingdom.campaign.units.get_mut(garrison).unwrap().besieged_by = besieger as u8;
    (g, garrison, besieger)
}

/// `Battle_Frame` (`004b0000.c:6940`) runs `Turn_Tick` then `Units_Tick`, so a season's sortie is fought on the
/// allowance the unit held going in: `Battle_ReturnToCampaign` charges an AI winner `moveAllowance - 1`, and the sweep's
/// `Army_Tick` rewrites the allowance only afterwards. Ablation: `raise_sorties(.., &seasonal_sorties(..))` after `sweep_units()`.
#[test]
fn a_season_sortie_is_fought_before_the_sweep_rewrites_the_allowance() {
    let (mut g, garrison, besieger) = world();
    for (id, men) in [(garrison, 400), (besieger, 30)] {
        let u = g.kingdom.campaign.units.get_mut(id).unwrap();
        (u.men, u.troops[TroopType::Peasant.index()]) = (men, men);
    }
    g.kingdom.campaign.units.get_mut(garrison).unwrap().move_allowance = 5;
    g.kingdom.turn.phase = Phase::SeasonEnd;
    g.kingdom.turn.step = 0;
    g.kingdom.turn.players_turn_open = true;
    g.turn = Some(TurnProgress::default());

    run_phase_tick(&mut g);

    assert!(g.kingdom.campaign.units.get(besieger).is_none(), "the besieger lost");
    let won = g.kingdom.campaign.units.get(garrison).expect("the garrison won");
    assert_eq!(won.moves_used, 4, "charged on the allowance it held going in");
}
