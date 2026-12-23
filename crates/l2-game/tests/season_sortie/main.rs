//! #41, #44, B323: the sorties a season's end hands up, driven through the interactive turn engine.

use l2_game::turn::{self, TurnStep};
use l2_game::engagement::Answer;
use l2_game::Game;
use l2_kingdom::unit::{TroopType, Unit, UnitKind};

const HUMAN: u8 = 1;
const AI: u8 = 2;

fn army(g: &mut Game, owner: u8, county: u8, men: i32) -> usize {
    let mut u = Unit::new(UnitKind::Army, owner, county * 4, 4);
    u.men = men;
    u.troops[TroopType::Peasant.index()] = men;
    u.county = county;
    u.home_county = county;
    u.owner_is_human = owner == HUMAN;
    g.kingdom.campaign.units.spawn(u).expect("a free slot")
}

/// Counties 1..=6 in a chain: the AI holds 1, 3, 5 and 6 (5 and 6 are the populous block, so 1 and 3
/// secede) and each of 1 and 3 holds an AI garrison besieged by a human army. Returns `(garrison, besieger)` pairs.
fn world(fixed: bool) -> (Game, Vec<(usize, usize)>) {
    let mut g = Game::new(0x5EA5);
    g.player = HUMAN;
    g.prefs.tip_screens = false;
    g.kingdom.set_county_count(6);
    l2_testkit::chain_neighbours!(g.kingdom);
    for id in 1..=6usize {
        let c = &mut g.kingdom.counties[id];
        c.population = if id >= 5 { 900 } else { 200 };
        c.happiness = 70;
        c.grain = 60_000;
        c.owner = if id == 2 || id == 4 { HUMAN } else { AI };
    }
    for realm in [HUMAN, AI] {
        let r = &mut g.kingdom.realms[realm as usize];
        (r.in_play, r.strength, r.gold, r.lord) = (true, 3, 5_000, realm - 1);
    }
    g.kingdom.realms[HUMAN as usize].is_human = true;
    l2_kingdom::conquest::recount_realm_counties(&g.kingdom.counties, &mut g.kingdom.realms);
    g.kingdom.season_next = 2;
    g.kingdom.options.fight_humans_only_byte = 1;
    g.kingdom.options.quirks.set_reproduced(l2_net::Quirk::SeasonSortieIsNeverAsked, !fixed);
    let pairs = [1u8, 3].map(|county| {
        g.kingdom.counties[county as usize].castle_type = 2;
        let garrison = army(&mut g, AI, county, 100);
        let besieger = army(&mut g, HUMAN, county + 1, 100);
        l2_kingdom::station::restore(&mut g.kingdom.counties, &mut g.kingdom.campaign.units, &[(garrison, county)])
            .unwrap();
        let b = g.kingdom.campaign.units.get_mut(besieger).unwrap();
        (b.besieging_county, b.siege_seasons_left) = (county, 9);
        g.kingdom.campaign.units.get_mut(garrison).unwrap().besieged_by = besieger as u8;
        (garrison, besieger)
    });
    (g, pairs.to_vec())
}

/// One turn to the next season's end, declining every battle asked; the questions put, in order.
fn season(g: &mut Game) -> Vec<(usize, usize)> {
    g.kingdom.turn.players_turn_open = true;
    g.kingdom.turn.phase = l2_kingdom::phase::Phase::PlayersTurn;
    for realm in g.kingdom.realms.iter_mut() {
        realm.ai_step = l2_kingdom::AI_STEP_DONE;
    }
    g.kingdom.realms[HUMAN as usize].ai_step = 1;
    let mut asked = Vec::new();
    let mut step = turn::begin_turn(g);
    for _ in 0..turn::MAX_TICKS {
        step = match step {
            TurnStep::Done(_) => return asked,
            TurnStep::Ask(q) => {
                assert!(!q.is_siege, "a sortie is a field battle");
                asked.push((q.attacker, q.defender));
                turn::answer_battle(g, Answer::Decline)
            }
            TurnStep::Report(_) => turn::dismiss_report(g),
            TurnStep::Running => turn::tick_turn(g),
            TurnStep::Stuck => panic!("stuck"),
        };
    }
    panic!("the turn never came round");
}

/// B323 fixed: each garrison a seceding county marches out is offered to its human besieger, one after the other.
/// Ablation: the `p.sorties` pop in `advance`, or the push arm of `raise_idle_battle`.
#[test]
fn two_garrisons_released_in_one_pass_each_ask_their_besieger() {
    let (mut g, pairs) = world(true);
    assert_eq!(season(&mut g), pairs, "one question per sortie, in the order the pass released them");
}

/// B323 reproduced, the original's default: the season fade covers the prompt, so nothing is asked and the
/// garrison stands beside the besieger. Ablation: the settlement filter in `seasonal_sorties`.
#[test]
fn by_default_a_seasonal_sortie_that_would_ask_is_never_asked() {
    let (mut g, pairs) = world(false);
    assert!(season(&mut g).is_empty(), "no question");
    for (garrison, besieger) in pairs {
        assert_eq!(g.kingdom.campaign.units.get(garrison).map(|u| u.besieged_by), Some(besieger as u8));
    }
}

/// Two sorties raised together with no turn in hand: the second waits behind the first. Ablation: the push arm.
#[test]
fn a_second_sortie_waits_for_the_first_answer() {
    let (mut g, pairs) = world(true);
    let sorties: Vec<_> = pairs
        .iter()
        .zip([1u8, 3])
        .map(|(&(m, o), county)| l2_kingdom::units_tick::Encounter { mover: m, occupant: o, county })
        .collect();
    turn::raise_sorties(&mut g, &sorties);
    assert_eq!(turn::pending_question(&g).map(|q| q.attacker), Some(pairs[0].0));
    assert!(matches!(turn::answer_battle(&mut g, Answer::Decline), TurnStep::Report(_)), "the first is settled");
    let TurnStep::Ask(q) = turn::dismiss_report(&mut g) else { panic!("the second is asked") };
    assert_eq!((q.attacker, q.defender), pairs[1]);
}
