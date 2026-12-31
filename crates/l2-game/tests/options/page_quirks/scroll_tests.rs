use super::*;
use l2_game::input::Rect;

/// Ablation: `fire` not calling `scroll_quirks` on the quirks page.
#[test]
fn the_last_quirk_is_reached_by_the_down_arrow() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let rows = options::quirk_rows();
    let lines = options::quirk_items().len();
    assert!(lines > options::QUIRK_ROWS, "the list fits; this proves nothing");

    let last = rows.len() - 1;
    for _ in 0..lines - options::QUIRK_ROWS {
        arrow(&mut screen, &mut game, &assets, true);
    }
    assert_eq!(screen.quirk_top(), lines - options::QUIRK_ROWS);
    let (x, y) = mid(OptionsScreen::quirk_hit(false, screen.quirk_top(), options::QUIRK_ROWS - 1));
    click(&mut screen, &mut game, &assets, x, y);
    assert!(!options::quirk_reproduced(rows[last], &game), "{} did not toggle", rows[last].entry);
}

/// Ablation: dropping the `min(max)` clamp in `scroll_quirks`.
#[test]
fn quirk_scrolling_stops_at_both_ends() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let max = options::quirk_items().len() - options::QUIRK_ROWS;

    arrow(&mut screen, &mut game, &assets, false);
    assert_eq!(screen.quirk_top(), 0);
    for _ in 0..max + 5 {
        arrow(&mut screen, &mut game, &assets, true);
    }
    assert_eq!(screen.quirk_top(), max);
}

/// Issue #107: the arrow that cannot move is hidden and the bugs in view are named; #153: by
/// bug number, the headings not counted.
/// Ablation: `quirk_arrows_shown` returning `[true, true]`; `quirk_span` counting headings.
#[test]
fn the_page_shows_where_the_list_is_scrolled() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let len = options::quirk_rows().len();
    let items = options::quirk_items();
    let max = items.len() - options::QUIRK_ROWS;
    let bugs = |top: usize| items[top..top + options::QUIRK_ROWS].iter().filter(|it| matches!(it, options::QuirkItem::Bug(_))).count();

    assert_eq!(screen.quirk_arrows_shown(), [false, true], "at the top");
    let (ux, uy, _) = options::QUIRK_SCROLL[0];
    assert!(!screen.widgets()[0].rect.contains(ux + 12, uy + 12), "the hidden up arrow takes a press");
    assert_eq!(screen.quirk_span(), format!("Showing 1-{} of {len}", bugs(0)));
    for _ in 0..max {
        arrow(&mut screen, &mut game, &assets, true);
    }
    assert_eq!(screen.quirk_arrows_shown(), [true, false], "at the end");
    assert_eq!(screen.quirk_span(), format!("Showing {}-{len} of {len}", len - bugs(max) + 1));
}

/// #153: a heading takes a line and no tick; every bug sits under its group's heading.
/// Ablation: `quirk_at` returning a bug for a heading's line; `quirk_items` without headings.
#[test]
fn a_heading_is_a_line_and_not_a_box() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let items = options::quirk_items();
    let rows = options::quirk_rows();
    assert_eq!(items[0], options::QuirkItem::Heading(l2_kingdom::Section::ScreenAndSound));
    let mut under = None;
    for it in &items {
        match *it {
            options::QuirkItem::Heading(s) => under = Some(s),
            options::QuirkItem::Bug(i) => assert_eq!(Some(rows[i].section), under, "{}", rows[i].entry),
        }
    }
    let before = (game.kingdom.options.quirks, game.presentation_quirks);
    let (hx, hy) = mid(OptionsScreen::quirk_hit(false, 0, 0));
    assert_eq!(OptionsScreen::quirk_at(false, 0, hx, hy), None);
    click(&mut screen, &mut game, &assets, hx, hy);
    assert_eq!((game.kingdom.options.quirks, game.presentation_quirks), before, "a heading took a press");
}

/// #276, C444: in every scroll position the last line in view is inside the window, clear of the pane, the arrows and OK.
/// Ablation: `lines` one more in either `QuirkLay`; either `pane` moved 16 px toward the list; the quirks OK on the bottom frame.
#[test]
fn the_quirks_list_pane_arrows_and_ok_sit_inside_the_window_and_apart() {
    let (x, y, cols, rows, _) = Page::Quirks.window();
    let inside = |r: Rect| r.x >= x + 16 && r.y >= y + 16 && r.x + r.w <= x + cols * 16 - 16 && r.y + r.h <= y + rows * 16 - 16;
    let apart = |a: Rect, b: Rect| a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
    for fine in [false, true] {
        let arrows = OptionsScreen::quirk_scroll(fine).map(|(x, y, _)| Rect::new(x, y, 24, 24));
        let list = OptionsScreen::quirk_list_area(fine);
        let mut places = vec![list, OptionsScreen::quirk_pane(fine), Page::Quirks.close_hit(), OptionsScreen::choice_hit(0), OptionsScreen::choice_hit(1)];
        places.extend(arrows);
        for (i, a) in places.iter().enumerate() {
            assert!(inside(*a), "fine {fine}: {a:?} is on the frame");
            assert!(places[i + 1..].iter().all(|b| apart(*a, *b)), "fine {fine}: {a:?} is under another part");
        }
        let lines = options::quirk_lay(fine).lines.min(options::quirk_items().len());
        for top in 0..=options::quirk_items().len() - lines {
            let last = OptionsScreen::quirk_hit(fine, top, lines - 1);
            assert!(last.y + last.h <= list.y + list.h && last.w <= list.w, "fine {fine}, top {top}: {last:?} leaves the list");
        }
    }
}

fn last_pitch(fine: bool) -> i32 {
    OptionsScreen::quirk_hit(fine, 0, 1).y - OptionsScreen::quirk_hit(fine, 0, 0).y
}

/// #371: the large list keeps rows 10 apart and scrolls to its end; ablation: FINE at a pitch of 9.
#[test]
fn the_fine_list_keeps_its_row_height_and_scrolls() {
    assert!(last_pitch(true) >= 10);
    let (mut game, mut assets) = world();
    assets.window_scale = 2;
    let mut screen = OptionsScreen::new(Page::Quirks);
    let mut canvas = l2_view::Canvas::new(640, 480);
    canvas.origin_y = Page::Quirks.lift();
    screen.draw(&Ctx { game: &mut game, assets: &assets }, &mut canvas);
    assert_eq!(screen.quirk_arrows_shown(), [false, true]);
    // C444: the arrows stand beside the narrower list. Ablation: `quirk_scroll` out of `OptionsScreen::widgets`.
    let (x, y, _) = OptionsScreen::quirk_scroll(true)[1];
    for _ in 0..options::quirk_items().len() {
        click(&mut screen, &mut game, &assets, x + 12, y + 12);
        screen.handle(Event::Release { x: x + 12, y: y + 12 }, &mut Ctx { game: &mut game, assets: &assets });
    }
    assert_eq!(screen.quirk_top(), options::quirk_items().len() - options::QUIRK_ROWS_FINE);
}
