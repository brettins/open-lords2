use super::*;
use l2_game::game::BattleControls;

fn row(page: Page, setting: Setting) -> l2_game::screens::options::Row {
    *page.rows().iter().find(|r| r.setting == setting).unwrap()
}

#[test]
/// Opt_ToggleFullScreen 0x00434B10's third branch, C283. Ablate `toggle(Setting::FullScreen, ctx)` in `fire`.
fn full_screen_flips_the_preference_and_leaves_the_panel() {
    let (mut game, assets) = world();
    let before = game.prefs.full_screen;
    let mut screen = OptionsScreen::new(Page::Display);
    let (x, y) = mid(row(Page::Display, Setting::FullScreen).hit());
    assert_eq!(press_and_wait(&mut screen, &mut game, &assets, x, y), Transition::Pop);
    assert_eq!(game.prefs.full_screen, !before);
    assert!(game.messages.waiting().is_empty(), "C238's refusal, 0x104, is gone");
}

#[test]
/// C283. Ablate the `Setting::Wide` or `Setting::SharpText` arm of `toggle`.
fn wide_screen_and_sharp_text_flip_their_preferences() {
    for (setting, read) in [
        (Setting::Wide, (|p: &Prefs| p.wide) as fn(&Prefs) -> bool),
        (Setting::SharpText, |p: &Prefs| p.sharp_text),
    ] {
        let (mut game, assets) = world();
        let before = read(&game.prefs);
        let mut screen = OptionsScreen::new(Page::Display);
        let (x, y) = mid(row(Page::Display, setting).hit());
        assert_eq!(press_and_wait(&mut screen, &mut game, &assets, x, y), Transition::Stay);
        assert_eq!(read(&game.prefs), !before, "{setting:?}");
    }
}

#[test]
/// C272 / C283. Ablate the `Setting::BattleControls` arm of `toggle`.
fn battle_controls_go_modern_and_back_without_touching_the_world() {
    let (mut game, assets) = world();
    let digest = l2_kingdom::save::checksum(&game.kingdom);
    let mut screen = OptionsScreen::new(Page::Advanced);
    let (x, y) = mid(row(Page::Advanced, Setting::BattleControls).hit());
    assert_eq!(game.prefs.battle_controls, BattleControls::Classic);
    press_and_wait(&mut screen, &mut game, &assets, x, y);
    assert_eq!(game.prefs.battle_controls, BattleControls::Modern);
    press_and_wait(&mut screen, &mut game, &assets, x, y);
    assert_eq!(game.prefs.battle_controls, BattleControls::Classic);
    assert_eq!(l2_kingdom::save::checksum(&game.kingdom), digest, "a seat's scheme is out of the digest");
}

#[test]
/// C62 / C283. Ablate the `Setting::OriginalBugs` arm of `fire`.
fn the_bugs_row_opens_the_quirks_page_over_the_panel() {
    let (mut game, assets) = world();
    let prefs = game.prefs;
    let mut screen = OptionsScreen::new(Page::Advanced);
    let (x, y) = mid(row(Page::Advanced, Setting::OriginalBugs).hit());
    assert_eq!(
        press_and_wait(&mut screen, &mut game, &assets, x, y),
        Transition::Push(ScreenId::Options(Page::Quirks))
    );
    assert_eq!(game.prefs, prefs);
}

#[test]
/// C283: the original rows keep their painter literals; ours go below them.
fn the_original_rows_stay_where_the_painters_put_them() {
    let at = |p: Page, s: Setting| row(p, s).widget_at;
    assert_eq!(at(Page::Display, Setting::Animations), (280, 204));
    assert_eq!(at(Page::Display, Setting::FullScreen), (280, 236));
    assert_eq!(at(Page::Advanced, Setting::FightHumansOnly), (280, 252));
    assert_eq!(Page::Sound.window(), (0x30, 0x60, 0x18, 0x0C, 1), "a page with no rows of ours is unchanged");
    for page in [Page::Advanced, Page::Display] {
        let (_, y, _, rows, _) = page.window();
        let last = page.rows().last().unwrap().hit();
        assert!(last.y + last.h < y + rows * 16, "{page:?}: the last row is inside the box");
        assert!(page.close_hit().y >= last.y, "{page:?}: OK is level with or below the last row");
    }
}
