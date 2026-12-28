//! #496: `Msg_Dismiss` (`0x00476768`) enters screen `0x1C` when it closes the letter that decided the
//! game (`00470000.c:2467`), whatever closed it. Another lord's obituary waits behind each letter here.

use super::*;
use l2_kingdom::victory::Outcome;

/// "Defeat!" (`L2.eng` 224) open, "Foiled again." (194) waiting, animations off.
fn defeat_open() -> (Game, Assets, Machine) {
    defeat_open_in(|_| ())
}

fn defeat_open_in(set_up: impl Fn(&mut Game)) -> (Game, Assets, Machine) {
    let (mut g, a, mut m) = world();
    ai_turns_over(&mut g);
    set_up(&mut g);
    g.campaign.ranking = l2_kingdom::victory::Ranking { opponents_remaining: 3, ..Default::default() };
    for (group, from) in [(224, 1), (194, 3)] {
        post(&mut g, Record { to: 0, from, group, category: category::ENDING, ..Record::default() });
    }
    open_the_scroll(&mut m, &mut g, &a);
    assert_eq!(g.outcome(), Outcome::Lost);
    (g, a, m)
}

fn lost(m: &Machine, g: &Game) {
    assert_eq!(m.ids(), vec![ScreenId::Conquest], "screen 0x1C");
    assert_eq!(g.outcome(), Outcome::Lost);
    assert_eq!(g.messages.queued(), 1, "the other lord's letter is not shown");
}

/// Ablation: the `return end` in `MapScreen::end_turn`.
#[test]
fn end_turn_over_the_defeat_letter_ends_the_game() {
    let (mut g, a, mut m) = defeat_open();
    send(&mut m, &mut g, &a, l2_game::screens::map::END_TURN_BUTTON.click());
    lost(&m, &g);
}

/// `Msg_Pump` (`0x00472E46`) closes the letter under a screen it does not run on.
/// Ablation: the `letter_closed` call in `Machine::dismiss_letter`.
#[test]
fn a_screen_opened_over_the_defeat_letter_ends_the_game() {
    let (mut g, a, mut m) = defeat_open();
    m.push(ScreenId::Court);
    tick(&mut m, &mut g, &a);
    lost(&m, &g);
}

/// The turn clock, on a network seat and in the original's own multiplayer mode. Ablation: the
/// `letter_closed` call in `Machine::update_screens`, the `dismiss_letter` call in `run_turn_clock`.
#[test]
fn the_turn_clock_running_out_over_the_defeat_letter_ends_the_game() {
    let lobby = vec![ScreenId::Setup(l2_game::screens::setup::SetupPage::Title), ScreenId::Lobby];
    for lockstep in [true, false] {
        let (mut g, a, mut m) = defeat_open();
        g.net.lockstep = lockstep;
        g.multiplayer = true;
        g.kingdom.options.time_limit = 1;
        for _ in 0..3_000 {
            if lockstep {
                let frame = l2_game::turn_clock::Frame::of(&g);
                g.turn_clock.tick(frame);
            }
            tick(&mut m, &mut g, &a);
            if m.top_id() != Some(ScreenId::Message) {
                break;
            }
        }
        // #233, C342: a network game's 0x1C leaves for the lobby at once.
        assert_eq!(m.ids(), if lockstep { lobby.clone() } else { vec![ScreenId::Conquest] });
        assert_eq!(g.outcome(), Outcome::Lost);
        assert!(g.messages.waiting().iter().any(|r| r.group == 194), "the other lord's letter is not shown");
    }
}

/// A season that turns under the letter leaves it up. Ablation: `Transition::Replace(ScreenId::Conquest)`
/// from `finish_turn` when the outcome is over.
#[test]
fn a_season_under_the_defeat_letter_waits_for_the_player_to_close_it() {
    let (mut g, a, mut m) = defeat_open_in(|g| {
        g.multiplayer = true;
        g.issue(l2_game::command::EndTurn {});
    });
    let before = g.kingdom.turn_count;
    for _ in 0..2_000 {
        tick(&mut m, &mut g, &a);
        if g.kingdom.turn_count > before {
            break;
        }
    }
    assert!(g.kingdom.turn_count > before, "the season turned: {:?}", g.kingdom.turn);
    for _ in 0..l2_view::fade::PHASES + 2 {
        tick(&mut m, &mut g, &a);
    }
    assert_eq!(m.top_id(), Some(ScreenId::Message), "Defeat! is still up: {:?}", m.ids());
    send(&mut m, &mut g, &a, Event::RightClick { x: 4, y: 4 });
    assert_eq!((m.top_id(), g.outcome()), (Some(ScreenId::Conquest), Outcome::Lost));
}
