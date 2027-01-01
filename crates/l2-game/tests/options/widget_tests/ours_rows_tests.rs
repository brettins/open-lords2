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
/// C455. Ablate the `Setting::SiegePackEvents` arm of `toggle`.
fn the_siege_pack_row_turns_its_events_off_and_on() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Advanced);
    let (x, y) = mid(row(Page::Advanced, Setting::SiegePackEvents).hit());
    assert!(game.kingdom.options.siege_pack_events);
    for on in [false, true] {
        assert_eq!(press_and_wait(&mut screen, &mut game, &assets, x, y), Transition::Stay);
        assert_eq!(game.kingdom.options.siege_pack_events, on);
    }
    // Ablation: the `lockstep` arm of `toggle`.
    game.net.lockstep = true;
    for (hosting, orders) in [(false, 0), (true, 1)] {
        game.net.hosting = hosting;
        press_and_wait(&mut screen, &mut game, &assets, x, y);
        assert_eq!(game.net.outbox.len(), orders, "only the host's press is sent");
    }
}

#[test]
/// #155: on by default, and the row turns it off. Ablate the `Setting::WasdPan` arm of `toggle`.
fn the_wasd_row_turns_map_panning_off_and_on() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Advanced);
    let (x, y) = mid(row(Page::Advanced, Setting::WasdPan).hit());
    assert!(game.prefs.wasd_pan, "on by default");
    assert_eq!(press_and_wait(&mut screen, &mut game, &assets, x, y), Transition::Stay);
    assert!(!game.prefs.wasd_pan);
    press_and_wait(&mut screen, &mut game, &assets, x, y);
    assert!(game.prefs.wasd_pan);
}

#[test]
/// #192: the three-way file's 1 Full screen and 2 Always both load as Yes.
/// Ablation, run: `v == 2` in `prefs::set`'s `KeepMouse` arm and the 1 row fails.
fn keep_mouse_is_on_by_default_and_the_three_way_values_still_load() {
    use l2_game::prefs::{decode, encode};
    assert!(Prefs::default().keep_pointer);
    for (old, on) in [("0", false), ("1", true), ("2", true)] {
        let text = encode(&Prefs::default()).replace("KeepMouse=1", &format!("KeepMouse={old}"));
        assert_eq!(decode(&text).keep_pointer, on, "KeepMouse={old}");
    }
}

#[test]
/// #192: Yes by default, in a window too; the row turns it off and on. Ablate the `Setting::KeepPointer` arm of `toggle`.
fn the_keep_mouse_row_is_yes_by_default_and_says_when_the_desktop_refuses() {
    use l2_game::screens::options::state_word;
    let (mut game, mut assets) = world();
    game.prefs.full_screen = false;
    let mut screen = OptionsScreen::new(Page::Advanced);
    let r = row(Page::Advanced, Setting::KeepPointer);
    let (x, y) = mid(r.hit());
    assert!(game.prefs.keep_pointer, "on by default");
    assert_eq!(press_and_wait(&mut screen, &mut game, &assets, x, y), Transition::Stay);
    assert!(!game.prefs.keep_pointer);
    assets.pointer_refused = true;
    assert_ne!(state_word(&r, &Ctx { game: &mut game, assets: &assets }), "Unavailable", "No asks for nothing");
    press_and_wait(&mut screen, &mut game, &assets, x, y);
    assert_eq!(state_word(&r, &Ctx { game: &mut game, assets: &assets }), "Unavailable");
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
    assert_eq!(options::DISPLAY_F5_NOTE_AT, (0x48, 0x108), "C290: the F5 note at its painter literal");
    assert_eq!(at(Page::Advanced, Setting::FightHumansOnly), (280, 252));
    assert_eq!(at(Page::Help, Setting::TipScreens), (240, 188));
    assert_eq!(at(Page::Help, Setting::StartGameHelp), (288, 252));
    assert_eq!(Page::Sound.window(), (0x30, 0x60, 0x18, 0x0C, 1), "a page with no rows of ours is unchanged");
    for page in [Page::Advanced, Page::Display, Page::Help] {
        let (_, y, _, rows, _) = page.window();
        let last = page.rows().last().unwrap().hit();
        assert!(last.y + last.h < y + rows * 16, "{page:?}: the last row is inside the box");
        assert!(page.close_hit().y >= last.y, "{page:?}: OK is level with or below the last row");
    }
}

#[test]
/// C290. Ablate `DIVIDER_H` in a row of ours, the `0x18` in `DISPLAY_DIVIDER_Y`, or the `draw_divider` call.
fn a_captioned_rule_separates_the_original_rows_from_ours() {
    assert_eq!(Page::Sound.divider_y(), None);
    for page in [Page::Advanced, Page::Display, Page::Help] {
        let rows = page.rows();
        let last = rows.iter().filter(|r| !r.is_ours()).last().unwrap();
        let y = page.divider_y().unwrap();
        assert!(y >= last.label_at.1 + options::OURS_ROW_H, "{page:?}");
        for (n, r) in rows.iter().filter(|r| r.is_ours()).enumerate() {
            let pitch = options::OURS_ROW_H * n as i32;
            assert_eq!(r.label_at.1, y + options::DIVIDER_H + pitch, "{page:?} {:?}", r.setting);
            assert_eq!(r.hit().y - r.label_at.1, last.hit().y - last.label_at.1, "{page:?}: widget beside label");
        }

        if page == Page::Display {
            assert!(options::DISPLAY_F5_NOTE_AT.1 + 0x10 < y, "the original's F5 note stays above the divider");
        }
        let (mut game, assets) = world();
        let mut screen = OptionsScreen::new(page);
        let mut canvas = l2_view::Canvas::screen();
        screen.draw(&Ctx { game: &mut game, assets: &assets }, &mut canvas);
        let x = rows[0].label_at.0 as usize;
        assert_eq!(canvas.at(x, (y + 8) as usize), l2_game::shell::font::TEXT, "{page:?}: the rule");
        let (bx, ..) = page.window();
        assert_ne!(canvas.at(bx as usize + 8, (y + 8) as usize), l2_game::shell::font::TEXT, "{page:?}: the rule starts at the labels");
    }
}

#[test]
/// #163, C414: films never have scan lines, whatever an older `prefs.ini` asks. Ablate the `Interlace` arm of `screens::movie::rows`.
fn no_film_has_scan_lines_and_an_older_file_that_asks_for_them_still_loads() {
    use l2_game::screens::movie::rows;
    use l2_smk::YScale;
    assert_eq!(rows(YScale::Interlace), YScale::Double, "each row twice: 0x0040B24C");
    assert_eq!(rows(YScale::One), YScale::One, "the 42 unscaled films");
    assert_eq!(rows(YScale::Double), YScale::Double);
    let text = l2_game::prefs::encode(&Prefs::default());
    assert!(!text.contains("VideoScanlines"));
    let old = text.replace("SharpText=0", "VideoScanlines=1\t; ours\nSharpText=1");
    assert_eq!(l2_game::prefs::decode(&old), Prefs { sharp_text: true, ..l2_game::prefs::decode(&text) });
}

/// #115: a page with rows of ours centres its box on the map area's height (y 24..474); the
/// machine draws it `lift` lower and maps the pointer back, so a click where the row shows acts.
/// Ablation, run: drop `map_y` from `Machine::handle` and the click misses Sharp text.
#[test]
fn a_page_with_rows_of_ours_sits_centred_on_the_map_area_and_its_rows_answer_there() {
    let (top, bottom) = (l2_view::campaign::NEAR.top(), l2_view::campaign::NEAR.bottom());
    for page in [Page::Display, Page::Advanced, Page::Help] {
        let (_, by, _, rows, _) = page.window();
        let (lo, hi) = (by + page.lift(), by + page.lift() + rows * 16);
        assert!((lo - top - (bottom - hi)).abs() <= 1, "{page:?}: {lo}..{hi} centred in {top}..{bottom}");
    }
    assert_eq!(Page::Sound.lift(), 0, "the original's own page stays put");
    let (mut game, assets) = world();
    game.prefs.tip_screens = false;
    let before = game.prefs.sharp_text;
    let mut m = Machine::new(ScreenId::Options(Page::Display));
    let (x, y) = mid(row(Page::Display, Setting::SharpText).hit());
    let y = y + Page::Display.lift();
    {
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        m.handle(Event::Click { x, y }, &mut ctx);
        m.handle(Event::Release { x, y }, &mut ctx);
    }
    for _ in 0..l2_game::press::DELAYED_FRAMES {
        m.update(&mut Ctx { game: &mut game, assets: &assets });
    }
    assert_ne!(game.prefs.sharp_text, before);
}

#[test]
/// C301. Ablate the `Setting::TipsOnce` arm of `toggle`, `tips_read = 0` in its `TipScreens` arm,
/// or `tips_once: true` in `Prefs::default`.
fn tips_once_is_yes_by_default_and_no_is_the_original_every_launch() {
    let (mut game, assets) = world();
    assert!(game.prefs.tips_once, "C301: Yes by default, the maintainer's choice against App_WinMain 00400000.c:8251");
    let mut screen = OptionsScreen::new(Page::Help);
    let once = mid(row(Page::Help, Setting::TipsOnce).hit());
    l2_game::tip::dismissed(&mut game, 201);
    assert_eq!(game.prefs.tips_read, 0b10, "kept from the first tip closed, with nothing pressed");
    assert_eq!(press_and_wait(&mut screen, &mut game, &assets, once.0, once.1), Transition::Stay);
    assert_eq!((game.prefs.tips_once, game.prefs.tips_read), (false, 0), "No is the original: none kept");
    l2_game::tip::dismissed(&mut game, 200);
    assert_eq!(game.prefs.tips_read, 0, "nothing is kept while the row says No");
    press_and_wait(&mut screen, &mut game, &assets, once.0, once.1);
    assert_eq!((game.prefs.tips_once, game.prefs.tips_read), (true, 0b11), "Yes keeps the tips already read");

    let tips = mid(row(Page::Help, Setting::TipScreens).hit());
    press_and_wait(&mut screen, &mut game, &assets, tips.0, tips.1);
    assert_eq!(game.prefs.tips_read, 0, "FUN_00476A5D on the flip: every tip unshown, the kept ones too");
    assert!(!game.tips.shown(200));

    game.tips.resume();
    press_and_wait(&mut screen, &mut game, &assets, once.0, once.1);
    press_and_wait(&mut screen, &mut game, &assets, once.0, once.1);
    assert_eq!(game.prefs.tips_read, 0, "C262's resume marks tips nobody read; Yes keeps none of them");
    game.prefs.tips_read = 0b110;
    press_and_wait(&mut screen, &mut game, &assets, once.0, once.1);
    assert_eq!((game.prefs.tips_once, game.prefs.tips_read), (false, 0), "No keeps none");
}
