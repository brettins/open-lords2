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

/// Issue #107: the arrow that cannot move is hidden. Ablation: `quirk_arrows_shown` returning `[true, true]`.
#[test]
fn the_arrow_that_cannot_scroll_is_hidden() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    assert_eq!(screen.quirk_arrows_shown(), [false, true], "at the top");
    let (ux, uy, _) = options::QUIRK_SCROLL[0];
    assert!(!screen.widgets()[0].rect.contains(ux + 12, uy + 12), "the hidden up arrow takes a press");
    for _ in 0..options::quirk_items().len() - options::QUIRK_ROWS {
        arrow(&mut screen, &mut game, &assets, true);
    }
    assert_eq!(screen.quirk_arrows_shown(), [true, false], "at the end");
}

/// #153: every bug sits under its group's heading. Ablation: `quirk_items` without headings.
#[test]
fn a_heading_is_a_line_over_its_group() {
    let items = options::quirk_items();
    let rows = options::quirk_rows();
    assert_eq!(items[0], options::QuirkItem::Heading(l2_kingdom::Section::Battles));
    let mut under = None;
    for it in &items {
        match *it {
            options::QuirkItem::Heading(s) => under = Some(s),
            options::QuirkItem::Bug(i) => assert_eq!(Some(rows[i].section), under, "{}", rows[i].entry),
        }
    }
}

/// #276, C444: in every scroll position the last line in view is inside the window, clear of the arrows, the choices and OK.
/// Ablation: `QUIRK_ROWS_FINE` 39; `QUIRK_ROWS` 25, which ends the first page on a heading; the quirks OK on the bottom frame.
#[test]
fn the_quirks_list_arrows_and_ok_sit_inside_the_window_and_apart() {
    let (x, y, cols, rows, _) = Page::Quirks.window();
    let inside = |r: Rect| r.x >= x + 16 && r.y >= y + 16 && r.x + r.w <= x + cols * 16 - 16 && r.y + r.h <= y + rows * 16 - 16;
    let apart = |a: Rect, b: Rect| a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
    assert!(matches!(options::quirk_items()[options::QUIRK_ROWS - 1], options::QuirkItem::Bug(_)), "a heading with none of its bugs");
    for fine in [false, true] {
        let list = OptionsScreen::quirk_list_area(fine);
        let mut places = vec![list, Page::Quirks.close_hit(), OptionsScreen::choice_hit(0), OptionsScreen::choice_hit(1)];
        places.extend(options::QUIRK_SCROLL.map(|(x, y, _)| Rect::new(x, y, 24, 24)));
        for (i, a) in places.iter().enumerate() {
            assert!(inside(*a), "fine {fine}: {a:?} is on the frame");
            assert!(places[i + 1..].iter().all(|b| apart(*a, *b)), "fine {fine}: {a:?} is under another part");
        }
        let lines = options::quirk_lay(fine).view().min(options::quirk_items().len());
        for top in 0..=options::quirk_items().len() - lines {
            let hits: Vec<Rect> = (0..lines).map(|s| OptionsScreen::quirk_hit(fine, top, s)).collect();
            for (i, r) in hits.iter().enumerate() {
                assert!(r.x >= list.x && r.x + r.w <= list.x + list.w && r.y + r.h <= list.y + list.h, "fine {fine}, top {top}: {r:?} leaves the list");
                assert!(hits[i + 1..].iter().all(|b| apart(*r, *b)), "fine {fine}, top {top}: {r:?} is under another line");
            }
        }
    }
}

/// C444, #371: fine, the second column begins with a group's heading, rows 10 apart. Ablation: `first_column` returning `lay.lines`.
#[test]
fn the_second_column_begins_with_a_heading() {
    let (items, hit) = (options::quirk_items(), |s| OptionsScreen::quirk_hit(true, 0, s));
    let second = (1..items.len()).find(|s| hit(*s).x > hit(0).x).expect("two columns");
    assert_eq!(hit(second).y, hit(0).y);
    assert!(matches!(items[second], options::QuirkItem::Heading(_)) && hit(1).y - hit(0).y >= 10);
}

/// #639: a half-size list at an odd scale would not be whole screen pixels. Ablation, run: fine from scale 2 up.
#[test]
fn at_an_odd_scale_the_list_is_the_plain_one() {
    let (mut game, mut assets) = world();
    for (scale, fine) in [(1, false), (2, true), (3, false), (4, true), (5, false)] {
        assets.window_scale = scale;
        let mut canvas = l2_view::Canvas::new(640, 480);
        canvas.origin_y = Page::Quirks.lift();
        OptionsScreen::new(Page::Quirks).draw(&Ctx { game: &mut game, assets: &assets }, &mut canvas);
        assert_eq!(canvas.has_fine(), fine, "scale {scale}");
    }
}
