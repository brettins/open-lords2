//! #169, C307: Display's fold, the Battlefield view page, and the view box's switch.

use super::*;
use l2_game::game::BattleControls;

fn row(page: Page, setting: Setting) -> l2_game::screens::options::Row {
    *page.rows().iter().find(|r| r.setting == setting).unwrap()
}

#[test]
/// C291: Display has room for four rows of ours. Ablate the `Setting::BattleView` arm of `fire`.
fn displays_last_row_opens_the_battlefield_page_and_changes_nothing() {
    let (mut game, assets) = world();
    let prefs = game.prefs;
    assert_eq!(Page::Display.ours_rows(), 4, "C422: the county map's zoom adds a fourth");
    let r = row(Page::Display, Setting::BattleView);
    assert!(r.is_button());
    let mut screen = OptionsScreen::new(Page::Display);
    let (x, y) = mid(r.hit());
    assert_eq!(
        press_and_wait(&mut screen, &mut game, &assets, x, y),
        Transition::Push(ScreenId::Options(Page::Battlefield))
    );
    assert_eq!(game.prefs, prefs);
}

#[test]
/// The page covers the panel it opens from. Ablate `Page::Battlefield => BATTLEFIELD` in `rows`.
fn the_battlefield_page_is_displays_box_with_the_zoom_and_the_view_box() {
    assert_eq!(Page::Battlefield.window(), Page::Display.window());
    assert_eq!(Page::Battlefield.close_at(), Page::Display.close_at());
    assert_eq!((Page::Battlefield.screen_id(), Page::Battlefield.group()), (None, None), "ours");
    let rows = Page::Battlefield.rows();
    let settings: Vec<_> = rows.iter().map(|r| r.setting).collect();
    assert_eq!(settings, [Setting::BattleZoom, Setting::MinimapView]);
    for (ours, theirs) in rows.iter().zip(Page::Display.rows()) {
        assert_eq!((ours.label_at, ours.widget_at, ours.state_x), (theirs.label_at, theirs.widget_at, theirs.state_x));
    }
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Battlefield);
    let (x, y) = mid(rows[0].hit());
    assert!(!game.prefs.battle_zoomed_out);
    assert_eq!(press_and_wait(&mut screen, &mut game, &assets, x, y), Transition::Stay);
    assert!(game.prefs.battle_zoomed_out, "C291's row, moved here");
    // #300. Ablation: the `BattleZoom if ctx.game.net.lockstep` arm in `toggle`.
    game.net.lockstep = true;
    assert!(!options::value(Setting::BattleZoom, &Ctx { game: &mut game, assets: &assets }), "the host's, not this seat's");
    assert_eq!(press_and_wait(&mut screen, &mut game, &assets, x, y), Transition::Stay);
    assert!(game.prefs.battle_zoomed_out, "a network game holds the row");
    let said = game.net.notice.take().map(|(text, _)| text);
    assert_eq!(said.as_deref(), Some(l2_game::screens::battlefield::ZOOM_HELD), "and says why");
    game.net.lockstep = false;
    let mut canvas = l2_view::Canvas::screen();
    screen.draw(&Ctx { game: &mut game, assets: &assets }, &mut canvas);
}

#[test]
/// Ablate `unwrap_or(self.battle_controls == …)` in `Prefs::minimap_view_on`, the
/// `Setting::MinimapView` arm of `toggle`, or the `MinimapView` arm of `prefs::set`.
fn the_view_box_follows_the_battle_controls_until_the_player_chooses() {
    let (mut game, assets) = world();
    let r = row(Page::Battlefield, Setting::MinimapView);
    let word = |game: &mut Game| if value(Setting::MinimapView, game, &assets) { "On" } else { "Off" };
    assert_eq!(r.words, options::Words::OnOff);
    assert_eq!(game.prefs.minimap_view, None);
    assert_eq!(word(&mut game), "Off", "Classic controls: the original's panel");
    game.prefs.battle_controls = BattleControls::Modern;
    assert_eq!(word(&mut game), "On", "Modern controls");
    let kept = l2_game::prefs::decode(&l2_game::prefs::encode(&game.prefs));
    assert_eq!(kept.minimap_view, None, "unset stays unset in the file");

    let mut screen = OptionsScreen::new(Page::Battlefield);
    let (x, y) = mid(r.hit());
    assert_eq!(press_and_wait(&mut screen, &mut game, &assets, x, y), Transition::Stay);
    assert_eq!(game.prefs.minimap_view, Some(false), "the press is the player's own choice");
    game.prefs.battle_controls = BattleControls::Classic;
    press_and_wait(&mut screen, &mut game, &assets, x, y);
    assert_eq!(game.prefs.minimap_view, Some(true));
    assert_eq!(word(&mut game), "On", "and Classic controls no longer decide it");
    for choice in [Some(true), Some(false)] {
        let p = Prefs { minimap_view: choice, ..Prefs::default() };
        assert_eq!(l2_game::prefs::decode(&l2_game::prefs::encode(&p)).minimap_view, choice);
    }
}

#[test]
/// FUN_004BB978 0x004BB978, `DAT_004E31B0[0x43]`: the fold is still Display to the tick gate.
/// Ablate `Page::Battlefield` in `turn_clock::screen_byte`'s 0x43 arm.
fn the_fold_holds_the_clock_as_display_does() {
    use l2_game::turn_clock::screen_byte;
    assert_eq!(screen_byte(ScreenId::Options(Page::Battlefield)), Some(0x43));
    assert_eq!(screen_byte(ScreenId::Options(Page::Display)), Some(0x43));
}

#[test]
/// #267: the Battlefield view row counts the page's two switches. Ablate the `BattleView` arm in `draw_panel`.
fn the_battlefield_view_row_says_how_many_switches_are_on() {
    let (mut game, assets) = world();
    let word = |game: &mut Game| options::battle_view_word(&Ctx { game, assets: &assets });
    assert_eq!(word(&mut game), "None on");
    let mut screen = OptionsScreen::new(Page::Display);
    let mut drawn = |game: &mut Game| {
        let mut canvas = l2_view::Canvas::screen();
        screen.draw(&Ctx { game, assets: &assets }, &mut canvas);
        canvas.pixels.clone()
    };
    let none = drawn(&mut game);
    game.prefs.battle_zoomed_out = true;
    assert_ne!(drawn(&mut game), none, "the row draws its word");
    assert_eq!(word(&mut game), "1 of 2 on");
    game.prefs.minimap_view = Some(true);
    assert_eq!(word(&mut game), "Both on");
    game.prefs.battle_zoomed_out = false;
    game.prefs.minimap_view = Some(false);
    assert_eq!(word(&mut game), "None on");
}
