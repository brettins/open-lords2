//! #41, #44, B325: the sorties a season's end hands up, driven through the interactive turn engine.

mod battle_saves;
mod held_saves;
mod over_the_map;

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

/// The AI holds 1, 3, 5 and 6 of a chain (`secession_chain!`), so 1 and 3 secede; each of them holds an AI garrison besieged by a human army. Returns `(garrison, besieger)` pairs.
fn world(fixed: bool) -> (Game, Vec<(usize, usize)>) {
    let mut g = Game::new(0x5EA5);
    g.player = HUMAN;
    g.prefs.tip_screens = false;
    l2_testkit::secession_chain!(g.kingdom, ai: AI, other: HUMAN);
    g.kingdom.realms[HUMAN as usize].is_human = true;
    l2_kingdom::conquest::recount_realm_counties(&g.kingdom.counties, &mut g.kingdom.realms);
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

fn players_turn(g: &mut Game) {
    g.kingdom.turn.players_turn_open = true;
    g.kingdom.turn.phase = l2_kingdom::phase::Phase::PlayersTurn;
    for realm in g.kingdom.realms.iter_mut() {
        realm.ai_step = l2_kingdom::AI_STEP_DONE;
    }
    g.kingdom.realms[HUMAN as usize].ai_step = 1;
}

/// One turn to the next season's end, declining every battle asked; the questions put, in order.
fn season(g: &mut Game) -> Vec<(usize, usize)> {
    season_with_reports(g).0
}

/// [`season`], and how many reports were shown.
fn season_with_reports(g: &mut Game) -> (Vec<(usize, usize)>, usize) {
    players_turn(g);
    let mut asked = Vec::new();
    let mut shown = 0;
    let mut step = turn::begin_turn(g);
    for _ in 0..turn::MAX_TICKS {
        step = match step {
            TurnStep::Done(_) => return (asked, shown),
            TurnStep::Ask(q) => {
                assert!(!q.is_siege, "a sortie is a field battle");
                asked.push((q.attacker, q.defender));
                turn::answer_battle(g, Answer::Decline)
            }
            TurnStep::Report(_) => {
                shown += 1;
                turn::dismiss_report(g)
            }
            TurnStep::Running => turn::tick_turn(g),
            TurnStep::Stuck => panic!("stuck"),
        };
    }
    panic!("the turn never came round");
}

/// B325 fixed: each garrison a seceding county marches out is offered to its human besieger, one after the other.
/// Ablation: the `p.sorties` pop in `advance`, or the push arm of `raise_idle_battle`.
#[test]
fn two_garrisons_released_in_one_pass_each_ask_their_besieger() {
    let (mut g, pairs) = world(true);
    assert_eq!(season(&mut g), pairs, "one question per sortie, in the order the pass released them");
}

/// B325 reproduced, the original's default: the season fade covers the prompt, so nothing is asked and the
/// garrison stands beside the besieger. Ablation: the settlement filter in `seasonal_sorties`.
#[test]
fn by_default_a_seasonal_sortie_that_would_ask_is_never_asked() {
    let (mut g, pairs) = world(false);
    assert!(season(&mut g).is_empty(), "no question");
    for (garrison, besieger) in pairs {
        assert_eq!(g.kingdom.campaign.units.get(garrison).map(|u| u.besieged_by), Some(besieger as u8));
    }
}

/// C388: the besieger's player leaves with the question asked, and the season ends as it is settled; the map fades it
/// from `net.done` (#493). Ablation: `hand_to_map` in `settle_unseated`.
#[test]
fn a_season_that_ends_as_a_player_leaves_still_gets_its_fade() {
    use l2_net::PlayerSlot;
    let (mut g, _) = world(true);
    g.kingdom.turn.players_turn_open = true;
    g.kingdom.turn.phase = l2_kingdom::phase::Phase::PlayersTurn;
    g.kingdom.realms.iter_mut().for_each(|r| r.ai_step = l2_kingdom::AI_STEP_DONE);
    let mut step = turn::begin_turn(&mut g);
    while matches!(step, TurnStep::Running) {
        step = turn::tick_turn(&mut g);
    }
    assert!(matches!(step, TurnStep::Ask(_)), "{step:?}");
    g.seats = vec![(PlayerSlot::new(0), 4), (PlayerSlot::new(1), HUMAN)];
    g.apply(PlayerSlot::new(0), &l2_game::command::ToComputer { realm: HUMAN }.into());
    assert!(turn::pending_question(&g).is_none() && g.net.done.is_some(), "the season ended unseen");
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

/// B325 reproduced, reported case: the sortie is fought and its scroll lost to the fade (`g_screenId = 0x13`, 004a0000.c:2988,
/// overwritten by 0x23). Ablation: the `unseen = None` after `seasonal_sorties` in `run_phase_tick`.
#[test]
fn by_default_a_reported_seasonal_sortie_is_fought_and_its_scroll_lost() {
    let (mut g, pairs) = world(false);
    g.kingdom.options.fight_humans_only_byte = 0;
    let (asked, shown) = season_with_reports(&mut g);
    assert_eq!((asked.len(), shown), (0, 0), "no question and no scroll");
    for (garrison, besieger) in pairs {
        assert!(g.kingdom.campaign.units.get(garrison).is_none_or(|u| u.besieged_by != besieger as u8), "it was fought");
    }
}

/// #385: a human's Proceed on a siege while a turn runs asks the battle prompt, and a second one waits behind the first answer.
/// Ablation: the `Settlement::Prompt` arm of `launch_assault`, or the `queued_assault_level` read in `raise_battle`.
#[test]
fn an_assault_on_a_human_besieger_is_asked_and_a_second_waits() {
    let (mut g, pairs) = world(true);
    for &(_, besieger) in &pairs {
        g.kingdom.campaign.units.get_mut(besieger).unwrap().siege_seasons_left = 0;
    }
    let _ = turn::begin_turn(&mut g);
    for &(_, besieger) in &pairs {
        turn::launch_assault(&mut g, besieger);
    }
    for &(garrison, besieger) in &pairs {
        let TurnStep::Ask(q) = turn::tick_turn(&mut g) else { panic!("the assault is asked") };
        assert_eq!((q.attacker, q.defender, q.is_siege), (besieger, garrison, true));
        turn::answer_battle(&mut g, Answer::Decline);
        let _ = turn::dismiss_report(&mut g);
    }
}
