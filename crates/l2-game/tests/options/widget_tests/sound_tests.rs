use super::*;
use l2_game::input::Event;
use l2_game::press;
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::screens::options::{Page, Setting};

/// **Ablation, run:** return `0` from `OptionsScreen::take_clicks` and the first
/// assertion goes red (`left: 0`). Deleting the countdown instead turns the
/// second red, which is what that assertion is for: a silence after a toggle
/// that never ran would prove nothing.
#[test]
fn a_row_clicks_on_the_press_and_is_silent_when_it_acts() {
    let (mut game, assets) = world();
    game.prefs.tip_screens = false;
    let before = game.prefs.music;
    let mut m = Machine::new(ScreenId::Options(Page::Sound));
    let row = Page::Sound.rows().iter().find(|r| r.setting == Setting::Music).unwrap();
    let (x, y) = mid(row.hit());
    {
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        m.handle(Event::Click { x, y }, &mut ctx);
        m.handle(Event::Release { x, y }, &mut ctx);
    }
    assert_eq!(m.clicks(), 1, "the press is Widget_Test's kind-5 Sound_RestartSlot(1)");
    for _ in 0..press::DELAYED_FRAMES {
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        m.update(&mut ctx);
    }
    assert_ne!(game.prefs.music, before, "the toggle must have run for its silence to mean anything");
    assert_eq!(m.clicks(), 1, "the delayed fire plays nothing");
}

