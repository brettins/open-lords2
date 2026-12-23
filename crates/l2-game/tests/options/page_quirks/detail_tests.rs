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

/// #276: the words beside the box that fixes every bug take no press; the box does.
/// Ablation: `parent_hit` as wide as its words.
#[test]
fn the_count_beside_the_fix_all_box_takes_no_press() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let p = OptionsScreen::parent_hit(false);
    click(&mut screen, &mut game, &assets, p.x + p.w + 30, p.y + p.h / 2);
    assert_eq!(options::quirk_group(&game), l2_net::Group::AllReproduced);
    click(&mut screen, &mut game, &assets, p.x + 1, p.y + 1);
    assert_eq!(options::quirk_group(&game), l2_net::Group::AllFixed);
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
        assert!(detail.is_ascii() && !detail.contains('_') && detail.contains("Fixed: "), "{}: {detail}", row.entry);
        // #303: a row is a sentence; the code is the box's last word. Ablation: `quirk_strip` without its code.
        assert!(!line.contains(row.entry) && options::quirk_strip(row).ends_with(&format!("({})", row.entry)), "{}", row.entry);
    }
}

/// #276: a window twice 640x480 or more draws the list on the fine plane, a line shorter
/// than the plain one; a row there takes the pointer and the press at its own pitch.
/// Ablation: `QUIRK_FINE_FROM` at 9; `fit_quirks` out of `handle`; `fine_claim` out of `draw_quirks`;
/// `fine_plane` without `origin_y`.
#[test]
fn a_large_window_lays_the_list_out_at_half_size() {
    let (mut game, mut assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let mut canvas = l2_view::Canvas::new(640, 480);
    screen.draw(&Ctx { game: &mut game, assets: &assets }, &mut canvas);
    assert!(!canvas.has_fine(), "a 640x480 window drew the list fine");
    assert_ne!(screen.quirk_arrows_shown(), [false; 2]);

    assets.window_scale = 2;
    let lift = Page::Quirks.lift();
    assert_ne!(lift, 0, "the page has no lift; this proves less");
    canvas.origin_y = lift;
    screen.draw(&Ctx { game: &mut game, assets: &assets }, &mut canvas);
    assert!(canvas.has_fine());
    let strip = OptionsScreen::quirk_strip_area(true);
    let on = |y: i32| canvas.fine.as_ref().unwrap().on[(y + lift) as usize * canvas.width + strip.x as usize];
    assert!(on(strip.y + strip.h - 1) && !on(strip.y + strip.h), "the fine band is not where the rows take the pointer");
    let fits = options::quirk_items().len() <= options::quirk_lay(true).lines;
    assert_eq!(screen.quirk_arrows_shown() == [false; 2], fits, "the arrows show when the list is longer than the page");
    let last = options::quirk_rows().len() - 1;
    for _ in 0..=last {
        key(&mut screen, &mut game, &assets, Key::Down);
    }
    let slot = screen.quirk_slot(last).expect("the last bug is in view");
    let r = OptionsScreen::quirk_hit(true, 0, slot);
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

/// #276: drawn fine, the fix-all box takes a press a little up and left of itself and none on its words.
/// Ablation: `parent_hit`'s pad added to the right as well.
#[test]
fn the_half_size_fix_all_box_takes_a_press_beside_it_but_not_on_its_words() {
    let (mut game, mut assets) = world();
    assets.window_scale = 2;
    let mut screen = OptionsScreen::new(Page::Quirks);
    let (plain, p) = (OptionsScreen::parent_hit(false), OptionsScreen::parent_hit(true));
    click(&mut screen, &mut game, &assets, plain.x + plain.w - 3, plain.y + 2);
    assert_eq!(options::quirk_group(&game), l2_net::Group::AllReproduced, "the words took the press");
    click(&mut screen, &mut game, &assets, p.x + 1, p.y + 1);
    assert_eq!(options::quirk_group(&game), l2_net::Group::AllFixed);
}

/// #303: a highlighted bug's explanation is a box on the list, at either size; none, no box.
/// Ablation: `draw_quirk_tip` out of `draw_quirks`.
#[test]
fn a_highlighted_bug_draws_its_explanation_box() {
    let (mut game, mut assets) = world();
    for scale in [1, 2] {
        assets.window_scale = scale;
        let mut screen = OptionsScreen::new(Page::Quirks);
        let fills = |screen: &mut OptionsScreen, game: &mut Game| {
            let mut canvas = l2_view::Canvas::new(640, 480);
            screen.draw(&Ctx { game, assets: &assets }, &mut canvas);
            let on = canvas.fine.as_ref().map_or(&canvas, |f| &f.plane);
            on.pixels.iter().filter(|p| **p == l2_game::tooltip::INK).count()
        };
        let bare = fills(&mut screen, &mut game);
        key(&mut screen, &mut game, &assets, Key::Down);
        assert!(screen.quirk_highlight().is_some());
        let lit = fills(&mut screen, &mut game);
        assert!(lit > bare + 500, "scale {scale}: no box beside the highlighted row ({bare} then {lit})");
    }
}

/// #303: the pointer still on a row brings its box up after the game's own tool-tip rest, not before,
/// and a move on the row starts the rest over; a box that is up follows the pointer to the next
/// row at once, and leaves with it.
/// Ablation: `rest_quirk` out of `update`; `self.tip &= at.is_some()` or `self.rest = 0` out of `point_quirk`.
#[test]
fn the_pointers_box_waits_a_second_then_follows_the_pointer() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let mut ctx = Ctx { game: &mut game, assets: &assets };
    let on = |slot: usize| OptionsScreen::quirk_hit(false, 0, slot);
    let rest = (l2_game::tooltip::REST_MS / l2_game::TICK_MS) as usize;
    screen.handle(Event::Pointer { x: on(1).x + 30, y: on(1).y + 1 }, &mut ctx);
    for _ in 0..rest {
        screen.update(&mut ctx);
    }
    assert!(screen.quirk_highlight().is_some() && !screen.quirk_tip_shown(), "the box came up early");
    screen.handle(Event::Pointer { x: on(1).x + 40, y: on(1).y + 1 }, &mut ctx);
    for _ in 0..rest {
        screen.update(&mut ctx);
    }
    assert!(!screen.quirk_tip_shown(), "a move on the row did not start the rest over");
    screen.update(&mut ctx);
    assert!(screen.quirk_tip_shown() && screen.take_redraw());
    screen.handle(Event::Pointer { x: on(2).x + 30, y: on(2).y + 1 }, &mut ctx);
    assert!(screen.quirk_tip_shown(), "the box did not follow the pointer");
    screen.handle(Event::Pointer { x: on(2).x + on(2).w + 4, y: on(2).y + 1 }, &mut ctx);
    assert!(!screen.quirk_tip_shown());
    screen.handle(Event::Pointer { x: on(1).x + 30, y: on(1).y + 1 }, &mut ctx);
    screen.update(&mut ctx);
    assert!(!screen.quirk_tip_shown(), "a row pointed at again did not wait again");
}
