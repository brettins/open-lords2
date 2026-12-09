use super::*;

/// Ablation: `fire` not calling `scroll_quirks` on the quirks page.
#[test]
fn the_last_quirk_is_reached_by_the_down_arrow() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let rows = options::quirk_rows();
    assert!(rows.len() > options::QUIRK_ROWS, "the list fits; this proves nothing");

    let last = rows.len() - 1;
    for _ in 0..rows.len() - options::QUIRK_ROWS {
        arrow(&mut screen, &mut game, &assets, true);
    }
    assert_eq!(screen.quirk_top(), rows.len() - options::QUIRK_ROWS);
    let (x, y) = mid(OptionsScreen::quirk_hit(options::QUIRK_ROWS - 1));
    click(&mut screen, &mut game, &assets, x, y);
    assert!(!options::quirk_reproduced(rows[last], &game), "{} did not toggle", rows[last].entry);
}

/// Ablation: dropping the `min(max)` clamp in `scroll_quirks`.
#[test]
fn quirk_scrolling_stops_at_both_ends() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let max = options::quirk_rows().len() - options::QUIRK_ROWS;

    arrow(&mut screen, &mut game, &assets, false);
    assert_eq!(screen.quirk_top(), 0);
    for _ in 0..max + 5 {
        arrow(&mut screen, &mut game, &assets, true);
    }
    assert_eq!(screen.quirk_top(), max);
}

/// Issue #107: the arrow that cannot move is hidden and the rows in view are named.
/// Ablation: `quirk_arrows_shown` returning `[true, true]`; `quirk_span` ignoring `top`.
#[test]
fn the_page_shows_where_the_list_is_scrolled() {
    let (mut game, assets) = world();
    let mut screen = OptionsScreen::new(Page::Quirks);
    let len = options::quirk_rows().len();
    let max = len - options::QUIRK_ROWS;

    assert_eq!(screen.quirk_arrows_shown(), [false, true], "at the top");
    let (ux, uy, _) = options::QUIRK_SCROLL[0];
    assert!(!screen.widgets()[0].rect.contains(ux + 12, uy + 12), "the hidden up arrow takes a press");
    assert_eq!(screen.quirk_span(), format!("Rows 1-{}", options::QUIRK_ROWS));
    for _ in 0..max {
        arrow(&mut screen, &mut game, &assets, true);
    }
    assert_eq!(screen.quirk_arrows_shown(), [true, false], "at the end");
    assert_eq!(screen.quirk_span(), format!("Rows {}-{len}", max + 1));
}

/// Ablation: the quirks OK back at C283's (0x228, 0x1B0), on the bottom frame; QUIRK_ROWS at 18.
#[test]
fn the_quirks_list_arrows_and_ok_sit_inside_the_window() {
    let (x, y, cols, rows, _) = Page::Quirks.window();
    let inside = |r: l2_game::input::Rect| {
        r.x >= x + 16 && r.y >= y + 16 && r.x + r.w <= x + cols * 16 - 16 && r.y + r.h <= y + rows * 16 - 16
    };
    let ok = Page::Quirks.close_hit();
    assert!(inside(ok), "the OK at {ok:?} is on the frame");
    let arrows = Page::Quirks.widgets();
    assert_eq!(arrows.len(), 2);
    for w in &arrows {
        assert!(inside(w.rect), "an arrow at {:?} is on the frame", w.rect);
    }
    let last = OptionsScreen::quirk_hit(options::QUIRK_ROWS - 1);
    assert!(inside(last), "the last row in view at {last:?} is on the frame");
    let next = OptionsScreen::quirk_hit(options::QUIRK_ROWS);
    assert!(!inside(next), "a row the window has room for is hidden");
    assert!(arrows[1].rect.y + arrows[1].rect.h <= OptionsScreen::quirk_hit(0).y, "the down arrow reaches the first row");
}
