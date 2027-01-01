//! C466: Escape on a setup page asks. App_WndProc 0x004B29BE sets g_quitRequest = 1 there. [V]

use l2_game::audio::scene;
use l2_game::game::Assets;
use l2_game::input::{Event, Key, Rect};
use l2_game::press;
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::screens::confirm::{Ask, STONE_BOX, STONE_WIDGETS};
use l2_game::screens::setup::SetupPage;
use l2_game::{tooltip, turn_clock, Game};
use l2_view::Canvas;

const ESCAPE: Event = Event::KeyDown(Key::Escape);

fn on(page: SetupPage) -> (Machine, Game, Assets) {
    (Machine::new(ScreenId::Setup(page)), Game::new(1), Assets::placeholder())
}

fn send(m: &mut Machine, game: &mut Game, assets: &Assets, event: Event) {
    m.handle(event, &mut Ctx { game, assets });
}

fn press_hand(m: &mut Machine, game: &mut Game, assets: &Assets, hand: usize) {
    let at = STONE_WIDGETS[hand].rect;
    send(m, game, assets, Event::Click { x: at.x + 4, y: at.y + 4 });
    for _ in 0..press::DELAYED_FRAMES {
        m.update(&mut Ctx { game, assets });
    }
}

/// Ablation: `Transition::Quit` back in `SetupScreen::handle`.
#[test]
fn escape_asks_on_every_page_and_the_thumb_down_goes_back_to_it() {
    for page in SetupPage::ALL {
        let (mut m, mut game, assets) = on(page);
        let before = m.ids();
        send(&mut m, &mut game, &assets, ESCAPE);
        assert!(!m.should_quit(), "{page:?}");
        assert_eq!(m.top_id(), Some(ScreenId::Confirm(Ask::QuitSetup)), "{page:?}");
        press_hand(&mut m, &mut game, &assets, 1);
        assert_eq!(m.ids(), before, "{page:?}");
        assert!(!m.should_quit(), "{page:?}");
    }
}

/// Ablation: `Ask::QuitSetup` out of `answer`'s `Transition::Quit` arm.
#[test]
fn the_thumb_up_quits() {
    let (mut m, mut game, assets) = on(SetupPage::Skirmish);
    send(&mut m, &mut game, &assets, ESCAPE);
    press_hand(&mut m, &mut game, &assets, 0);
    assert!(m.should_quit());
}

/// Ablation: `|| self.ask == Ask::QuitSetup` in `ConfirmScreen::handle`.
#[test]
fn a_second_escape_answers_no_whatever_the_bug_switch() {
    for fixed in [false, true] {
        let (mut m, mut game, assets) = on(SetupPage::Skirmish);
        game.presentation_quirks.escape_closes_what_is_open = fixed;
        let before = m.ids();
        send(&mut m, &mut game, &assets, ESCAPE);
        send(&mut m, &mut game, &assets, ESCAPE);
        assert_eq!(m.ids(), before, "fixed {fixed}");
        assert!(!m.should_quit(), "fixed {fixed}");
    }
}

/// Ablation: the `retain` in `scene`.
#[test]
fn the_question_leaves_the_music_alone() {
    for page in [SetupPage::Title, SetupPage::Skirmish] {
        let (mut m, mut game, assets) = on(page);
        let before = scene(&m, &game);
        send(&mut m, &mut game, &assets, ESCAPE);
        assert_eq!(scene(&m, &game), before, "{page:?}");
    }
}

/// Ablation: `Ask::QuitSetup` out of `tooltip::screen_byte`'s 0x1F arm, and *"End your turn"* shows over the menu.
#[test]
fn the_side_panels_tips_stay_off_the_question() {
    let (_, game, _) = on(SetupPage::Title);
    let ladder = |id| tooltip::ladder_of(tooltip::screen_byte(id, &game, None));
    assert_eq!(ladder(ScreenId::Confirm(Ask::QuitSetup)), 0);
    assert_ne!(ladder(ScreenId::Confirm(Ask::Quit)), 0);
    assert_eq!(turn_clock::screen_byte(ScreenId::Confirm(Ask::QuitSetup)), Some(0x1F));
}

/// Ablations: the `QuitSetup` arm in `ConfirmScreen::draw`, and CONFIRM_BOX is drawn, off STONE_BOX; `darkens`.
#[test]
fn the_question_is_drawn_round_its_hands_on_a_darker_page() {
    let (mut m, mut game, assets) = on(SetupPage::Options);
    let mut pictures = [Canvas::new(640, 480), Canvas::new(640, 480)];
    for canvas in &mut pictures {
        m.draw(&Ctx { game: &mut game, assets: &assets }, canvas);
        send(&mut m, &mut game, &assets, ESCAPE);
    }
    let page = pictures[0].clone();
    pictures[0].remap(&l2_view::dim::table(&m.shown_palette(&assets)));
    assert!(pictures[0].diff_count(&page) > 0);
    let at = pictures[0].diff_pixels(&pictures[1]);
    let (x0, y0, cols, rows) = STONE_BOX;
    let stone = Rect::new(x0, y0, cols * 16, rows * 16);
    assert!(at.iter().all(|&(x, y)| stone.contains(x, y)), "drawn off the box");
    for hand in STONE_WIDGETS {
        assert!(at.iter().any(|&(x, y)| hand.rect.contains(x, y)), "{hand:?}");
    }
}
