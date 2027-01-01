//! C474: a save under a battle question, or with battles waiting, asks again after a load. Ours: no load of the
//! original opens the question (`Game_StartTurnClock` `0x004976A1`) [V].

use super::battle_saves::{load, next_siege, sieges_due};
use super::*;
use l2_game::save;
use l2_kingdom::phase::Phase;

fn queued() -> (Game, Vec<l2_kingdom::units_tick::Encounter>) {
    let (g, pairs) = world(true);
    let e = pairs.iter().zip([1u8, 3]);
    let e = e.map(|(&(mover, occupant), county)| l2_kingdom::units_tick::Encounter { mover, occupant, county }).collect();
    (g, e)
}

/// Each question to the end of the turn's opening, every one declined.
fn play_out(g: &mut Game) -> Vec<(usize, usize)> {
    let mut asked = Vec::new();
    while let Some(q) = next_siege(g) {
        asked.push(q);
        let _ = turn::answer_battle(g, Answer::Decline);
        let _ = turn::dismiss_report(g);
    }
    asked
}

/// Ablations: `held_turn::encode` writing `None`; the `SINCE` arm in `held_turn::decode`.
#[test]
fn a_siege_question_is_asked_again_and_the_turn_goes_on_the_same() {
    let (mut g, _) = sieges_due();
    next_siege(&mut g).expect("the first siege");
    let mut back = load(&save::encode(&g));
    assert_eq!(turn::pending_question(&back), turn::pending_question(&g));
    let asked = play_out(&mut back);
    assert_eq!(asked.len(), 2);
    assert_eq!(asked, play_out(&mut g));
    assert_eq!(back.kingdom.campaign.units, g.kingdom.campaign.units);
}

/// Ablation: `held_turn::encode` writing `None`: the sweep starts again and takes a second season off the waiting army.
#[test]
fn a_siege_saved_while_it_is_fought_builds_no_other_twice() {
    let (mut g, pairs) = sieges_due();
    let waiting = pairs[0].1;
    g.kingdom.campaign.units.get_mut(waiting).unwrap().engines[0].ordered = 4;
    l2_kingdom::siege::recompute_build_time(&mut g.kingdom.campaign.units, waiting);
    let left = |g: &Game| g.kingdom.campaign.units.get(waiting).unwrap().siege_seasons_left;
    let before = left(&g);
    assert_eq!(next_siege(&mut g).map(|q| q.0), Some(pairs[1].1));
    assert!(turn::take_the_field(&mut g));
    let mut back = load(&save::encode(&g));
    assert!(back.battle.is_some());
    for w in [&mut g, &mut back] {
        let _ = turn::finish_battle(w);
        let _ = turn::dismiss_report(w);
        assert_eq!((play_out(w).len(), left(w)), (0, before - 1));
    }
    assert_eq!(back.kingdom.campaign.units, g.kingdom.campaign.units);
}

/// Ablation: `p.question.is_none()` in `between_battles`.
#[test]
fn a_field_battle_question_is_asked_again() {
    let (mut g, sorties) = queued();
    turn::raise_sorties(&mut g, &sorties[..1]);
    let back = load(&save::encode(&g));
    assert!(turn::pending_question(&g).is_some());
    assert_eq!(turn::pending_question(&back), turn::pending_question(&g));
}

/// Ablation: `sorties.is_empty()` in `between_battles`, saved on the first one's report.
#[test]
fn a_battle_waiting_behind_another_is_still_asked() {
    let (mut g, sorties) = queued();
    turn::raise_sorties(&mut g, &sorties);
    let _ = turn::answer_battle(&mut g, Answer::Decline);
    let mut back = load(&save::encode(&g));
    let _ = turn::dismiss_report(&mut back);
    assert_eq!(turn::pending_question(&back).map(|q| q.county), Some(3));
}

/// After End turn, a load gives the turn back once the battle is settled, as the original's `aiStep = 1` does [V].
/// Ablation: `reopen_players_turn` in `save::resume`.
#[test]
fn a_question_after_end_turn_gives_the_turn_back() {
    let (mut g, sorties) = queued();
    (g.kingdom.turn.phase, g.kingdom.turn.step) = (Phase::PlayersTurn, 0);
    let _ = turn::begin_turn(&mut g);
    assert!(turn::players_turn_ended(&g));
    turn::raise_sorties(&mut g, &sorties);
    let _ = turn::begin_turn(&mut g);
    let mut back = load(&save::encode(&g));
    for _ in &sorties {
        assert!(turn::pending_question(&back).is_some());
        let _ = turn::answer_battle(&mut back, Answer::Decline);
        let _ = turn::dismiss_report(&mut back);
    }
    assert!(!turn::turn_in_flight(&back));
    assert_eq!(back.kingdom.turn.phase, Phase::PlayersTurn);
}

/// C468: a question is worth a save with no order given. Ablation: `pending_question` in `worth_saving`.
#[test]
fn an_exit_over_a_question_offers_the_save() {
    let (mut g, _) = sieges_due();
    assert!(!turn::worth_saving(&g));
    next_siege(&mut g).expect("the first siege");
    assert!(turn::worth_saving(&g));
    g.prefs.exit_to_menu = true;
    assert_eq!(l2_game::screens::exit_menu::ask(&g), l2_game::screen::ScreenId::ExitToMenu);
}

/// Ablation: the `skirmish` test in `held_turn::encode`.
#[test]
fn a_skirmish_save_takes_no_turn_from_the_game_before() {
    let (mut g, _) = sieges_due();
    next_siege(&mut g).expect("the first siege");
    assert!(turn::take_the_field(&mut g));
    g.battle.as_mut().expect("the field").skirmish = true;
    let back = save::decode(&save::encode(&g), l2_kingdom::tables::Tables::DEFAULT).expect("loads");
    assert!(!turn::turn_in_flight(&back));
}

/// C451: the letters of the season that asked, not the one before. Ablation: the tail's report in `newest_report`.
#[test]
fn a_question_at_the_seasons_end_keeps_that_seasons_letters() {
    let (mut g, _) = world(true);
    g.prefs.season_scroll = true;
    g.kingdom.options.advanced_farming = true;
    for county in &mut g.kingdom.counties {
        county.dryness = l2_kingdom::weather::DRYNESS_MAX;
    }
    players_turn(&mut g);
    let mut step = turn::begin_turn(&mut g);
    while matches!(step, TurnStep::Running) {
        step = turn::tick_turn(&mut g);
    }
    assert!(matches!(step, TurnStep::Ask(_)), "{step:?}");
    assert!(g.messages.season_scroll_due());
    // County 2 secedes too, and a load lists letters by each county's owner at load (C451): compare county 4.
    let kept: Vec<_> = g.season.letters.iter().filter(|r| r.county == 4).copied().collect();
    assert!(!kept.is_empty());
    let back = load(&save::encode(&g));
    assert_eq!(back.season.letters, kept);
    assert!(back.messages.season_scroll_due());
}
