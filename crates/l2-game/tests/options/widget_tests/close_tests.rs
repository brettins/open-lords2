use super::*;
use l2_game::input::{Event, Key};
use l2_game::screen::{Ctx, Screen, Transition};
use l2_game::screens::options::{OptionsScreen, Page};

/// All four arms call `Ui_OkButtonClicked` (`0x0040E7E4`), whose first line is
/// `if (g_mouseLeftReleased == 0) return 0;`. Ours closed on the press.
///
/// **Ablation, run:** move the close test back to the `Event::Click` arm and the
/// first assertion goes red on the quirks page and on all four panels.
#[test]
fn the_close_button_answers_the_release_and_not_the_press() {
    for page in Page::ALL {
        let (mut game, assets) = world();
        let mut screen = OptionsScreen::new(page);
        let (x, y) = mid(page.close_hit());
        assert_eq!(click(&mut screen, &mut game, &assets, x, y), Transition::Stay, "{page:?} closed on the press");
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        assert_eq!(screen.handle(Event::Release { x, y }, &mut ctx), Transition::Pop, "{page:?} release");
    }
}

#[test]
fn the_panel_closes_two_ways_and_escape_is_not_one() {
    for page in Page::ALL {
        let (mut game, assets) = world();
        let mut screen = OptionsScreen::new(page);
        let (x, y) = mid(page.close_hit());
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        screen.handle(Event::Click { x, y }, &mut ctx);
        assert_eq!(screen.handle(Event::Release { x, y }, &mut ctx), Transition::Pop, "{page:?} button");
        assert_eq!(
            screen.handle(Event::KeyDown(Key::Escape), &mut ctx),
            Transition::Stay,
            "{page:?} escape: App_WndProc 0x004B29BE Menu_Quit, not this panel"
        );
        assert_eq!(
            screen.handle(Event::RightClick { x: 1, y: 1 }, &mut ctx),
            Transition::Pop,
            "{page:?} right-click"
        );
        assert_eq!(screen.handle(Event::KeyDown(Key::Enter), &mut ctx), Transition::Stay);
        assert_eq!(screen.handle(Event::KeyDown(Key::Space), &mut ctx), Transition::Stay);
    }
}

