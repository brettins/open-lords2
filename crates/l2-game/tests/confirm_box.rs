//! `App_WndProc` (`0x004B29BE`) `VK_ESCAPE` is `if (g_appPhase == 3)
//! Menu_Quit(); else g_quitRequest = 1;` — inside a game the key is the menu
//! item, and `Menu_Quit` (`0x004343F8`) is `Ui_OpenConfirm(0, 0xA0, 0xA0,
//! FUN_0043441C)`. Nothing quits until the box is answered.
//!
//! No install needed: `Assets::placeholder` has no `L2.eng` and no chrome, so
//! the prompt falls back to our transcription and the gauntlets to plain
//! buttons. Neither is what is asserted here — the transitions are.

use l2_game::game::Assets;
use l2_game::input::{Event, Key};
use l2_game::press;
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::screens::battlefield::{CONFIRM_NO, CONFIRM_YES};
use l2_game::screens::confirm::Ask;
use l2_game::Game;

fn world() -> (Game, Assets) {
    let mut g = Game::new(5);
    g.prefs.tip_screens = false;
    g.kingdom.set_county_count(3);
    l2_testkit::chain_neighbours!(g.kingdom);
    g.kingdom.realms[1].in_play = true;
    g.kingdom.realms[1].is_human = true;
    g.kingdom.realms[2].in_play = true;
    g.kingdom.counties[1].owner = 1;
    g.kingdom.counties[3].owner = 2;
    g.player = 1;
    g.selected = 1;
    (g, Assets::placeholder())
}

fn send(m: &mut Machine, game: &mut Game, assets: &Assets, event: Event) {
    let mut ctx = Ctx { game, assets };
    m.handle(event, &mut ctx);
}

fn answer(m: &mut Machine, game: &mut Game, assets: &Assets, at: l2_game::input::Rect) {
    send(m, game, assets, Event::Click { x: at.x + 4, y: at.y + 4 });
    for _ in 0..press::DELAYED_FRAMES {
        let mut ctx = Ctx { game, assets };
        m.update(&mut ctx);
    }
}

/// **Ablated** by putting `Transition::Pop` back on the map's Escape arm: the
/// stack is `[Campaign]` after the key and the first assertion goes red.
#[test]
fn escape_on_the_campaign_map_opens_the_exit_box_and_does_not_leave() {
    let (mut game, assets) = world();
    let mut m = Machine::new(ScreenId::Campaign);
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    assert_eq!(
        m.ids(),
        vec![ScreenId::Campaign, ScreenId::Confirm(Ask::Quit)],
        "the box is on top of the map, and the map is still there"
    );
    assert!(!m.should_quit(), "the key asks, it does not quit");
}

/// `FUN_0043441C`'s else: `g_screenId = g_screenIdSaved` — back to whatever
/// asked, and nothing else happens.
#[test]
fn no_returns_to_the_map_with_the_game_still_running() {
    let (mut game, assets) = world();
    let mut m = Machine::new(ScreenId::Campaign);
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    answer(&mut m, &mut game, &assets, CONFIRM_NO);
    assert_eq!(m.ids(), vec![ScreenId::Campaign], "the box closed, the map is back");
    assert!(!m.should_quit());
}

/// `FUN_0043441C`'s yes, single player: `g_quitRequest = 1`. (The `lom.256`
/// send-off on screen `0x45` that the original shows first is not built.)
#[test]
fn yes_leaves_the_game() {
    let (mut game, assets) = world();
    let mut m = Machine::new(ScreenId::Campaign);
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    assert!(!m.should_quit(), "not before the answer");
    answer(&mut m, &mut game, &assets, CONFIRM_YES);
    assert!(m.should_quit(), "the yes is the quit");
}

#[test]
fn the_gauntlet_is_held_for_twenty_frames_before_the_answer() {
    let (mut game, assets) = world();
    let mut m = Machine::new(ScreenId::Campaign);
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    send(&mut m, &mut game, &assets, Event::Click { x: CONFIRM_YES.x + 4, y: CONFIRM_YES.y + 4 });
    for _ in 1..press::DELAYED_FRAMES {
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        m.update(&mut ctx);
    }
    assert!(!m.should_quit(), "nineteen frames in, the gauntlet is still down");
    assert_eq!(m.ids().last().copied(), Some(ScreenId::Confirm(Ask::Quit)));
}

/// `Menu_NewGame` (`0x00433DBD`) — `Ui_OpenConfirm(1, …)`, group 10 index 1.
///
/// Its yes is `FUN_00433DEB`, which tears the game down; ours lands on the
/// front end's title page.
#[test]
fn the_new_game_box_answers_yes_by_leaving_for_the_front_end() {
    let (mut game, assets) = world();
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::Confirm(Ask::NewGame));
    answer(&mut m, &mut game, &assets, CONFIRM_YES);
    assert_eq!(
        m.ids().last().copied(),
        Some(ScreenId::Setup(l2_game::screens::setup::SetupPage::Title)),
        "the front end, not a quit"
    );
    assert!(!m.should_quit());
}

fn fixed_world() -> (Game, Assets) {
    let (mut game, assets) = world();
    game.presentation_quirks.escape_closes_what_is_open = true;
    (game, assets)
}

/// B300 fixed, ours: **ablated** by deleting both box guards on the exit-box push in `Machine::handle_event`:
/// the stack is `[Campaign, Confirm(Quit), Confirm(Quit)]` after the second key.
#[test]
fn fixed_a_second_escape_closes_the_exit_box_and_opens_no_other() {
    let (mut game, assets) = fixed_world();
    let mut m = Machine::new(ScreenId::Campaign);
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    assert_eq!(m.ids(), vec![ScreenId::Campaign], "the second key is the thumb down");
    assert!(!m.should_quit());
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    assert_eq!(m.ids(), vec![ScreenId::Campaign, ScreenId::Confirm(Ask::Quit)], "and the third asks again");
}

/// B300 fixed, ours: **ablated** by the same two guards: the exit box lands on top of the new-game box.
#[test]
fn fixed_escape_over_another_yes_no_box_answers_it_no() {
    let (mut game, assets) = fixed_world();
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::Confirm(Ask::NewGame));
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    assert_eq!(m.ids(), vec![ScreenId::Campaign], "closed, and no exit box");
    assert!(!m.should_quit());
}

/// B300 fixed, ours, issue #269: **ablated** by deleting the `MenuBar` arm in `Machine::handle_event`:
/// the exit box lands on the open menu.
#[test]
fn fixed_escape_closes_an_open_menu_and_opens_no_exit_box() {
    let (mut game, assets) = fixed_world();
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::MenuBar(0));
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    assert_eq!(m.ids(), vec![ScreenId::Campaign]);
}

/// B300 `[V]`, watched in the original (#269): the exit box comes up over the open menu, and No goes back to it.
/// **Ablated** by returning early from the Escape arm when a `MenuBar` is on top.
#[test]
fn escape_over_an_open_menu_puts_the_exit_box_over_it_and_no_returns_to_the_menu() {
    let (mut game, assets) = world();
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::MenuBar(0));
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    assert_eq!(m.ids(), vec![ScreenId::Campaign, ScreenId::MenuBar(0), ScreenId::Confirm(Ask::Quit)]);
    answer(&mut m, &mut game, &assets, CONFIRM_NO);
    assert_eq!(m.ids(), vec![ScreenId::Campaign, ScreenId::MenuBar(0)]);
}

/// B300 `[V]`, watched in the original (#20): Escape over the box saves the box as its own return screen,
/// so No leaves it up and only Yes gets out. **Ablated** by dropping `self.locked` from `ConfirmScreen::answer`.
#[test]
fn a_second_escape_locks_the_exit_box_and_only_yes_gets_out() {
    let (mut game, assets) = world();
    let mut m = Machine::new(ScreenId::Campaign);
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    assert_eq!(m.ids(), vec![ScreenId::Campaign, ScreenId::Confirm(Ask::Quit)], "no second box");
    answer(&mut m, &mut game, &assets, CONFIRM_NO);
    answer(&mut m, &mut game, &assets, CONFIRM_NO);
    assert_eq!(m.ids(), vec![ScreenId::Campaign, ScreenId::Confirm(Ask::Quit)], "No does not close it");
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    assert_eq!(m.ids(), vec![ScreenId::Campaign, ScreenId::Confirm(Ask::Quit)], "nor does Escape");
    assert!(!m.should_quit());
    answer(&mut m, &mut game, &assets, CONFIRM_YES);
    assert!(m.should_quit());
}

/// B300 `[V]` read from `Ui_OpenConfirm` 0x0040E6F2 writing prompt and callback: over another yes/no box
/// Escape turns it into the locked exit box. **Ablated** by not setting `self.ask` in `ConfirmScreen::handle`.
#[test]
fn escape_over_another_yes_no_box_turns_it_into_the_locked_exit_box() {
    let (mut game, assets) = world();
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::Confirm(Ask::NewGame));
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    assert_eq!(m.ids(), vec![ScreenId::Campaign, ScreenId::Confirm(Ask::Quit)]);
    answer(&mut m, &mut game, &assets, CONFIRM_NO);
    assert_eq!(m.ids(), vec![ScreenId::Campaign, ScreenId::Confirm(Ask::Quit)]);
}

/// B300 `[V]` from `App_WndProc` 0x004B29BE: Escape has no test of the gauntlet's countdown, so one pressed in it
/// still makes the exit box, and the pending No answers it. **Ablated** by gating the Escape arm on `!self.press.busy()`.
#[test]
fn escape_during_the_gauntlet_countdown_still_makes_the_locked_exit_box() {
    let (mut game, assets) = world();
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::Confirm(Ask::NewGame));
    send(&mut m, &mut game, &assets, Event::Click { x: CONFIRM_NO.x + 4, y: CONFIRM_NO.y + 4 });
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    for _ in 0..press::DELAYED_FRAMES {
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        m.update(&mut ctx);
    }
    assert_eq!(m.ids(), vec![ScreenId::Campaign, ScreenId::Confirm(Ask::Quit)]);
}

/// B300, network game: the exit box is our leave box (C257), not a locked quit. **Ablated** by dropping the `lockstep` arm in `ConfirmScreen::handle`.
#[test]
fn escape_over_a_yes_no_box_in_a_network_game_opens_the_leave_box() {
    let (mut game, assets) = world();
    game.net.lockstep = true;
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::Confirm(Ask::NewGame));
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    assert_eq!(m.ids(), vec![ScreenId::Campaign, ScreenId::Confirm(Ask::NewGame), ScreenId::Leave]);
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    assert_eq!(m.ids(), vec![ScreenId::Campaign, ScreenId::Confirm(Ask::NewGame)], "No returns to the question");
}

/// #355 fixed, ours, network game: the leave box goes over the question in Enhanced too.
/// **Ablated** by moving the `lockstep` arm in `ConfirmScreen::handle` back below the `fixed` one.
#[test]
fn fixed_escape_over_a_question_in_a_network_game_keeps_the_question_under_the_leave_box() {
    let (mut game, assets) = fixed_world();
    game.net.lockstep = true;
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::Confirm(Ask::NewGame));
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    assert_eq!(m.ids(), vec![ScreenId::Campaign, ScreenId::Confirm(Ask::NewGame), ScreenId::Leave]);
}

/// #355 fixed, ours: **ablated** by deleting the `stands_for_right_click` rewrite in `Machine::handle_event`:
/// the panel stays up.
#[test]
fn fixed_escape_closes_a_panel_and_opens_no_exit_box() {
    let (mut game, assets) = fixed_world();
    for panel in [
        ScreenId::Options(l2_game::screens::options::Page::Quirks),
        ScreenId::About,
        ScreenId::Help,
        ScreenId::Court,
        ScreenId::Supplies(1),
        ScreenId::Diplomacy,
        ScreenId::Armoury(1),
    ] {
        let mut m = Machine::new(ScreenId::Campaign);
        m.push(panel);
        send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
        assert_eq!(m.ids(), vec![ScreenId::Campaign], "{panel:?}");
    }
}

/// #355 fixed, ours: a panel that Escape does not close still gets no exit box over it.
/// **Ablated** by deleting the whole `(on_map || !fixed)` clause of the exit-box push in `Machine::handle_event`.
#[test]
fn fixed_escape_over_a_panel_it_does_not_close_changes_nothing() {
    let (mut game, assets) = fixed_world();
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::Rank);
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    assert_eq!(m.ids(), vec![ScreenId::Campaign, ScreenId::Rank]);
}

/// #355 `[V]`, `App_WndProc` 0x004B29BE: unfixed, the exit box goes over a panel.
/// **Ablated** by gating the Escape arm in `Machine::handle_event` on `on_map`.
#[test]
fn escape_over_a_panel_puts_the_exit_box_over_it() {
    let (mut game, assets) = world();
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::About);
    send(&mut m, &mut game, &assets, Event::KeyDown(Key::Escape));
    assert_eq!(m.ids(), vec![ScreenId::Campaign, ScreenId::About, ScreenId::Confirm(Ask::Quit)]);
}
