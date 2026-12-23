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
    l2_testkit::secession_chain!(g.kingdom, ai: 2, other: 3);
    l2_kingdom::conquest::recount_realm_counties(&g.kingdom.counties, &mut g.kingdom.realms);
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

/// `Season_Advance` fights its sortie before `Units_Tick` (004b0000.c:6940, 00490000.c:4718): the winner is charged
/// `moveAllowance - 1` on the allowance it held going in, before the sweep's `Army_Tick` rewrites it. Ours keeps that charge
/// where the original's `Units_ResetMoves` wipes it (issue #382); the test pins the order only. Ablation: `raise_sorties(..,
/// &seasonal_sorties(..))` after `sweep_units()`.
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
