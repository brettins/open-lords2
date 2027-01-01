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

/// The last campaign row over, so screen `0x1C` leaves for the title without a map file.
fn defeat_open_on_the_last_map() -> (Game, Assets, Machine) {
    defeat_open_in(|g| g.campaign.map = l2_game::victory::CAMPAIGN_LENGTH)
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
        l2_game::turn::end_turn_opening(&mut g).expect("phase 4, the clock's");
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

fn ok_button(g: &mut Game, a: &Assets) -> (i32, i32) {
    let letter = *g.messages.open().expect("the letter");
    let ok = l2_game::screens::message::window_frame(&Ctx { game: g, assets: a }, &letter).expect("a frame").ok_button();
    (ok.0 + 4, ok.1 + 4)
}

/// #524: the press on OK closes the letter, its release reaches screen `0x1C` (`Screen_FrameInput`, `0x0042FF10`, `00420000.c:7525`).
/// Ablation: the `end_screen_waits_for_its_click` arm, or `self.pressed = true`, in `ConquestScreen::handle`.
#[test]
fn the_letters_own_click_leaves_the_end_screen_up_when_fixed() {
    for fixed in [false, true] {
        let (mut g, a, mut m) = defeat_open_on_the_last_map();
        g.presentation_quirks.end_screen_waits_for_its_click = fixed;
        let (x, y) = ok_button(&mut g, &a);
        send(&mut m, &mut g, &a, Event::Click { x, y });
        assert_eq!(m.top_id(), Some(ScreenId::Conquest));
        send(&mut m, &mut g, &a, Event::Release { x, y });
        assert_eq!(m.top_id() == Some(ScreenId::Conquest), fixed);
        if fixed {
            send(&mut m, &mut g, &a, Event::Click { x, y });
            assert_eq!(m.top_id(), Some(ScreenId::Conquest));
            send(&mut m, &mut g, &a, Event::Release { x, y });
            assert_ne!(m.top_id(), Some(ScreenId::Conquest));
        }
    }
}

/// Ablation: hold back `Event::RightClick` with the release.
#[test]
fn a_right_click_still_closes_the_end_screen_when_fixed() {
    let (mut g, a, mut m) = defeat_open_on_the_last_map();
    g.presentation_quirks.end_screen_waits_for_its_click = true;
    send(&mut m, &mut g, &a, Event::RightClick { x: 4, y: 4 });
    assert_eq!(m.top_id(), Some(ScreenId::Conquest));
    send(&mut m, &mut g, &a, Event::RightClick { x: 4, y: 4 });
    assert_ne!(m.top_id(), Some(ScreenId::Conquest));
}

/// A double click on OK arrives as click, release, double click. Ablation: the held-back `Release` arm in `ConquestScreen::handle`.
#[test]
fn a_double_click_on_the_letter_leaves_the_end_screen_up_when_fixed() {
    let (mut g, a, mut m) = defeat_open_on_the_last_map();
    g.presentation_quirks.end_screen_waits_for_its_click = true;
    let (x, y) = ok_button(&mut g, &a);
    for e in [Event::Click { x, y }, Event::Release { x, y }, Event::DoubleClick { x, y }] {
        send(&mut m, &mut g, &a, e);
        assert_eq!(m.top_id(), Some(ScreenId::Conquest));
    }
}
