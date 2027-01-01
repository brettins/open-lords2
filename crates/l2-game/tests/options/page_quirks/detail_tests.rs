use super::*;

fn key(screen: &mut OptionsScreen, game: &mut Game, assets: &Assets, k: Key) {
    let mut ctx = Ctx { game, assets };
    assert_eq!(screen.handle(Event::KeyDown(k), &mut ctx), Transition::Stay);
}

/// #276: the pointer on a row's words highlights that bug, and off the rows it highlights none.
/// A heading's line keeps it. Ablation: `quirk_hit` back to the box's 12 px; the `None if` arm in `Event::Pointer`.
#[test]
fn pointing_at_a_rows_words_highlights_its_bug() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    assert_eq!(screen.quirk_highlight(), None);
    let r = OptionsScreen::quirk_hit(false, 0, 2);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    screen.handle(Event::Pointer { x: r.x + r.w - 2, y: r.y + 1 }, &mut ctx);
    assert_eq!(screen.quirk_highlight(), Some(1), "the third line is the second bug");
    let heading = OptionsScreen::quirk_hit(false, 0, 0);
    screen.handle(Event::Pointer { x: heading.x + 4, y: heading.y + 1 }, &mut ctx);
    assert_eq!(screen.quirk_highlight(), Some(1), "a heading's line dropped the highlight");
    screen.handle(Event::Pointer { x: r.x + r.w + 4, y: r.y + 1 }, &mut ctx);
    assert_eq!(screen.quirk_highlight(), None);
}

/// C444: the first choice fixes every plain bug and leaves the rule changes; the second has every bug back, and is kept in the prefs.
/// Ablation: `!quirk_changes_play(row)` out of `set_quirk_choice`; the `i == 1 ||` there.
#[test]
fn the_two_choices_fix_the_plain_bugs_and_give_the_whole_original_back() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let choose = |screen: &mut OptionsScreen, game: &mut Game, i: usize| {
        let (x, y) = mid(OptionsScreen::choice_hit(i));
        click(screen, game, &assets, x, y);
    };
    let rule = options::quirk_rows().into_iter().find(|r| options::quirk_changes_play(*r)).unwrap();
    choose(&mut screen, &mut game, 0);
    assert_eq!(options::quirk_choice(&game), Some(0));
    assert_eq!((game.kingdom.options.quirks, game.presentation_quirks), (Quirks::PLAIN, l2_game::game::Quirks::plain()));
    options::set_quirk(rule, false, &mut game);
    choose(&mut screen, &mut game, 0);
    assert!(options::quirk_ticked(rule, &game), "the first choice took a rule change off");
    choose(&mut screen, &mut game, 1);
    assert_eq!(options::quirk_choice(&game), Some(1));
    assert_eq!((game.kingdom.options.quirks, game.presentation_quirks), (Quirks::FAITHFUL, l2_game::game::Quirks::default()));
    assert_eq!(l2_game::game::fixes::ids(&game.prefs), "");
    let plain = options::quirk_rows()[0];
    options::set_quirk(plain, false, &mut game);
    assert_eq!(options::quirk_choice(&game), None, "one bug fixed is neither");
}

/// #276: a press on a row's words ticks it, as a press on its box does.
/// Ablation: `quirk_hit`'s width back to the box.
#[test]
fn a_press_on_a_rows_words_ticks_it() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let rows = options::quirk_rows();
    let r = OptionsScreen::quirk_hit(false, 0, 1);
    click(&mut screen, &mut game, &assets, r.x + r.w - 2, r.y + r.h - 1);
    assert!(options::quirk_ticked(rows[0], &game), "{}", rows[0].entry);
}

/// #276: Down walks every bug to the last and Up walks back, the list scrolling so the highlight
/// stays in view; Space ticks the highlighted bug and nothing before a highlight exists.
/// Ablation: `step_quirk` without its two `self.top =` lines; the `Key::Space` arm.
#[test]
fn up_down_and_space_work_the_list_without_a_pointer() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let rows = options::quirk_rows();
    let before = (game.kingdom.options.quirks, game.presentation_quirks);
    key(&mut screen, &mut game, &assets, Key::Space);
    assert_eq!((game.kingdom.options.quirks, game.presentation_quirks), before, "Space with no highlight");

    for want in 0..rows.len() {
        key(&mut screen, &mut game, &assets, Key::Down);
        assert_eq!(screen.quirk_highlight(), Some(want));
        assert!(screen.quirk_slot(want).is_some(), "{} is highlighted out of view", rows[want].entry);
    }
    key(&mut screen, &mut game, &assets, Key::Down);
    assert_eq!(screen.quirk_highlight(), Some(rows.len() - 1), "Down past the last bug");
    key(&mut screen, &mut game, &assets, Key::Space);
    assert!(options::quirk_ticked(rows[rows.len() - 1], &game));

    for want in (0..rows.len() - 1).rev() {
        key(&mut screen, &mut game, &assets, Key::Up);
        assert_eq!(screen.quirk_highlight(), Some(want));
        assert!(screen.quirk_slot(want).is_some(), "{} is highlighted out of view", rows[want].entry);
    }
    assert_eq!(screen.quirk_top(), 0, "the first group's heading is back in view");
}

/// #276: an arrow that scrolls the highlighted bug out of view drops the highlight, so the strip
/// never explains a row the player cannot see.
/// Ablation: the `self.hover = None` in `scroll_quirks`.
#[test]
fn scrolling_the_highlight_out_of_view_drops_it() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    key(&mut screen, &mut game, &assets, Key::Down);
    assert_eq!(screen.quirk_highlight(), Some(0));
    arrow(&mut screen, &mut game, &assets, true);
    assert_eq!(screen.quirk_highlight(), Some(0), "still in view under its heading's old line");
    arrow(&mut screen, &mut game, &assets, true);
    assert_eq!(screen.quirk_highlight(), None);
}

/// #276: every bug has an explanation that is not its row's line, in plain characters.
/// Ablation: a `PRESENTATION` field without its arm in `Quirks::detail`.
#[test]
fn every_bug_has_an_explanation_longer_than_its_row() {
    for row in options::quirk_rows() {
        let (line, detail) = (options::quirk_summary(row), options::quirk_detail(row));
        assert!(detail.len() > line.len() && detail != line, "{}: {detail}", row.entry);
        // C444: one sentence for the original and one for the fix. Ablation: a second sentence in either.
        let (was, fixed) = detail.split_once(" Fixed: ").unwrap();
        assert!([was, fixed].iter().all(|s| s.ends_with('.') && !s.contains(". ")) && was.len() <= 110, "{}: {detail}", row.entry);
        assert!(detail.is_ascii() && !detail.contains('_') && detail.contains("Fixed: "), "{}: {detail}", row.entry);
        // #303: a row is a sentence; the code is the pane's last word. Ablation: `quirk_words` without its code.
        assert!(!line.contains(row.entry) && options::quirk_words(row).last().unwrap().ends_with(row.entry), "{}", row.entry);
    }
}

/// #276, #639: at an even scale the list is on the fine plane, more lines in view than the plain one,
/// and at an odd one it is not; a row there takes the pointer and the press at its own pitch.
/// Ablation: `quirk_fine` false, or true from 2 up; `fit_quirks` out of `handle`; `fine_claim` out of `draw_quirks`;
/// `fine_plane` without `origin_y`.
#[test]
fn a_large_window_draws_the_list_at_half_size() {
    let (mut game, mut assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let mut canvas = l2_view::Canvas::new(640, 480);
    screen.draw(&Ctx { game: &mut game, assets: &assets }, &mut canvas);
    assert!(!canvas.has_fine(), "a 640x480 window drew the list fine");
    assert_ne!(screen.quirk_arrows_shown(), [false; 2]);
    assets.window_scale = 3;
    assert!(!options::quirk_fine(&assets), "half a frame pixel is one and a half of the screen's");

    assets.window_scale = 2;
    let lift = Page::Quirks.lift();
    assert_ne!(lift, 0, "the page has no lift; this proves less");
    canvas.origin_y = lift;
    screen.draw(&Ctx { game: &mut game, assets: &assets }, &mut canvas);
    assert!(canvas.has_fine());
    let list = OptionsScreen::quirk_list_area(true);
    let on = |y: i32| canvas.fine.as_ref().unwrap().on[(y + lift) as usize * canvas.width + list.x as usize];
    assert!(on(list.y + list.h - 1) && !on(list.y + list.h), "the fine band is not where the rows take the pointer");
    let last = options::quirk_rows().len() - 1;
    for _ in 0..=last {
        key(&mut screen, &mut game, &assets, Key::Down);
    }
    let slot = screen.quirk_slot(last).expect("the last bug is in view");
    let r = OptionsScreen::quirk_hit(true, screen.quirk_top(), slot);
    assert!(r.h < OptionsScreen::quirk_hit(false, 0, 1).h);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    screen.handle(Event::Pointer { x: r.x + 40, y: r.y + 1 }, &mut ctx);
    assert_eq!(screen.quirk_highlight(), Some(last));
    click(&mut screen, &mut game, &assets, r.x + 40, r.y + r.h - 1);
    assert!(options::quirk_ticked(options::quirk_rows()[last], &game));
}

/// #276: a window shrunk under the fine layout drops a highlight its shorter list no longer shows.
/// Ablation: `hide_hover` out of `fit_quirks`.
#[test]
fn a_shrunk_window_drops_a_highlight_that_left_the_view() {
    let (mut game, mut assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    assets.window_scale = 2;
    for _ in 0..options::quirk_rows().len() {
        key(&mut screen, &mut game, &assets, Key::Down);
    }
    assert_eq!(screen.quirk_highlight(), Some(options::quirk_rows().len() - 1));
    assets.window_scale = 1;
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    screen.handle(Event::PointerLeft, &mut ctx);
    assert_eq!(screen.quirk_highlight(), None);
}

/// #303, C444: a highlighted bug is explained in the pane, at either size, and the pointer on the pane keeps it.
/// Ablation: the `Some(i)` arm of `draw_pane`; `quirk_pane` out of the `Event::Pointer` arm.
#[test]
fn a_highlighted_bug_is_explained_in_the_pane() {
    let (mut game, mut assets) = world();
    for scale in [1, 2] {
        assets.window_scale = scale;
        let mut screen = OptionsScreen::new(Page::Quirks);
        let pane = OptionsScreen::quirk_pane(scale == 2);
        let look = |screen: &mut OptionsScreen, game: &mut Game| {
            let mut canvas = l2_view::Canvas::new(640, 480);
            screen.draw(&Ctx { game, assets: &assets }, &mut canvas);
            (pane.y..pane.y + pane.h).flat_map(|y| canvas.pixels[y as usize * 640 + pane.x as usize..][..pane.w as usize].to_vec()).collect::<Vec<u8>>()
        };
        let note = look(&mut screen, &mut game);
        key(&mut screen, &mut game, &assets, Key::Down);
        assert_ne!(look(&mut screen, &mut game), note, "scale {scale}: the pane did not change");
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        let (x, y) = mid(pane);
        screen.handle(Event::Pointer { x, y }, &mut ctx);
        assert_eq!(screen.quirk_highlight(), Some(0), "scale {scale}");
    }
}

/// C444: a notch of the wheel is three lines. Ablation: the `Event::Wheel` arm; `notches < 0` turned round.
#[test]
fn the_wheel_scrolls_the_list() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    screen.handle(Event::Wheel(-2), &mut ctx);
    assert_eq!(screen.quirk_top(), 6);
    screen.handle(Event::Wheel(1), &mut ctx);
    assert_eq!(screen.quirk_top(), 3);
}
