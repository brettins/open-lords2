use super::ours_rows_tests::row;
use super::*;

/// C469: each row changes its own size, at a window with no smaller one neither does, and *Mode* still reads Enhanced.
/// Ablations, run: the guard before `Setting::SmallMenus` in `toggle`; `menus_small` without its window.
#[test]
fn the_size_rows_change_their_own_size_and_leave_the_mode() {
    use l2_game::game::Experience;
    let (mut game, mut assets) = world();
    Experience::Enhanced.apply(&mut game.prefs);
    let sizes = |g: &l2_game::Game, a: &l2_game::game::Assets| {
        let n = l2_game::screen::nav::Nav::of(g, a);
        (n.menus, n.panel)
    };
    for (k, start) in [(1, false), (2, false), (3, true), (4, true)] {
        assets.window_scale = k;
        assert_eq!(sizes(&game, &assets), (start, false), "{k}: Enhanced's start");
        for (setting, want) in [(Setting::SmallMenus, (!start, false)), (Setting::SmallPanel, (start, true))] {
            let mut screen = OptionsScreen::new(Page::Enhanced);
            let (x, y) = mid(row(Page::Enhanced, setting).hit());
            press_and_wait(&mut screen, &mut game, &assets, x, y);
            assert_eq!(sizes(&game, &assets), if k == 1 { (false, false) } else { want }, "{k} {setting:?}");
            let kept = (game.prefs.small_menus, game.prefs.small_panel) == (None, false);
            assert_eq!(kept, k == 1, "{k} {setting:?}: the choice itself");
            assert_eq!(Experience::of(&game.prefs), Some(Experience::Enhanced));
            Experience::Enhanced.apply(&mut game.prefs);
        }
    }
    Experience::Classic.apply(&mut game.prefs);
    assert_eq!(sizes(&game, &assets), (false, false), "Classic's start");
}
