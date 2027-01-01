use super::*;
use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::screen::{Ctx, Screen};
use l2_game::shell::font;
use l2_game::scenario;
use l2_kingdom::tables::Tables;
use l2_mods::Platform;
use l2_view::Canvas;

/// **`FUN_00409429` is not `Ui_DrawBox`, and the difference is a whole 16-pixel
/// row of the menu drop-down.**
#[test]
fn the_drop_down_plate_has_no_top_rail() {
    let (mut game, assets) = world!();
    let Some(chrome) = assets.chrome.as_ref() else {
        l2_testkit::skip!("no Panels.pl8, so there is no box artwork to compare");
    };
    let _ = &mut game;

    // `FUN_0040C725`: `FUN_00409429(x, y + 0x12, 0x0C, rows)`, and the Help
    // menu's seven items make `(7 * 0x15) / 16 + 2` = 11 rows.
    const X: i32 = 40;
    const Y: i32 = 24;
    const COLS: i32 = 0x0C;
    const ROWS: i32 = 11;
    const CELL: i32 = l2_view::chrome::panels::CELL;

    let mut plate = Canvas::screen();
    chrome.draw_box(&mut plate, X, Y, COLS, ROWS, 2);

    // The second half of `FUN_00409429`, on its own, at the same place.
    let mut interior = Canvas::screen();
    for r in 0..(ROWS - 1) {
        for c in 0..(COLS - 2) {
            let frame = l2_view::chrome::panels::TEXTURE
                + (c as usize) % l2_view::chrome::panels::TEXTURE_DIM
                + ((r as usize) % l2_view::chrome::panels::TEXTURE_DIM)
                    * l2_view::chrome::panels::TEXTURE_DIM;
            chrome.draw_panel_frame(&mut interior, frame, X + CELL + c * CELL, Y + r * CELL);
        }
    }

    let mut differ = 0;
    for y in Y..Y + CELL {
        for x in (X + CELL)..(X + (COLS - 1) * CELL) {
            if plate.at(x as usize, y as usize) != interior.at(x as usize, y as usize) {
                differ += 1;
            }
        }
    }
    assert_eq!(
        differ,
        0,
        "the plate's top row is not the interior the original fills it with - \
         {differ} pixels of a {} x {CELL} band differ, which is the top rail we \
         should not be drawing",
        (COLS - 2) * CELL
    );

    for (c, label) in [(0, "top-left"), (COLS - 1, "top-right")] {
        for y in 0..CELL {
            for x in 0..CELL {
                let (px, py) = (X + c * CELL + x, Y + y);
                assert_eq!(
                    plate.at(px as usize, py as usize),
                    plate.at(px as usize, (py + CELL) as usize),
                    "the {label} cell is not the edge piece the row below it uses"
                );
            }
        }
    }
}

/// `FUN_0040C725`: the picked caption is drawn inside `DAT_005aea40 = 1`, flat.
/// Ablation: give the picked caption the embossed pen and the count is non-zero.
#[test]
fn the_picked_drop_down_caption_is_flat() {
    use l2_game::screens::menubar::{item_rect, titles, DropdownScreen};
    let (mut game, assets) = world!();
    let mut screen = DropdownScreen::new(0);
    let hit = {
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        let r = item_rect(&titles(&ctx), 0, 0);
        screen.handle(Event::Pointer { x: r.x + 4, y: r.y + 4 }, &mut ctx);
        r
    };
    assert_eq!(screen.hover(), Some(0));
    let canvas = draw(&mut screen, &mut game, &assets);

    // `FUN_004b414a(x + 8, item.y + y + 0x1e, 0x3f)`, 0xB cells by 0x10.
    let (x0, y0) = (hit.x + 8, hit.y + 2);
    let (mut caption, mut emboss) = (0, 0);
    for y in y0..y0 + 0x10 {
        for x in x0..x0 + 0xB * 16 {
            match canvas.at(x as usize, y as usize) {
                0x18 => caption += 1,
                c if c == font::SHADOW.0 || c == font::SHADOW.1 => emboss += 1,
                _ => {}
            }
        }
    }
    assert!(caption > 0, "no 0x18 caption under the highlight");
    assert_eq!(emboss, 0, "the picked caption carries the emboss pair");
}

/// `Ui_DrawMenuTitles` (`0x0040C5B0`): `FUN_004b414a(x - 2, y - 3, 0x3f)`, `(textWidth + 4) / 16 + 2` cells by 0x12,
/// under the open menu's word in 0x18; the other words keep 0x3F on the bar.
/// Ablation, run: `Style::new(colour)` in `draw_titles` embosses it; drop `draw_titles` from `DropdownScreen::draw`.
#[test]
fn the_open_menus_word_stands_on_a_black_plate() {
    use l2_game::screens::menubar::{title_text, titles, DropdownScreen};
    let (mut game, assets) = world!();
    for menu in 0..3 {
        let (t, word) = {
            let ctx = Ctx { game: &mut game, assets: &assets };
            (titles(&ctx), title_text(&ctx, menu))
        };
        let canvas = draw(&mut DropdownScreen::new(menu), &mut game, &assets);
        let w = (assets.shell.body.as_ref().expect("the body font").width(&word) + 4) / 16 * 16 + 32;
        let (x0, y0) = (t[menu].x - 2, 3);
        let ink = |x: i32, y: i32| canvas.at(x as usize, y as usize);
        let inks: Vec<u8> = (y0..y0 + 18).flat_map(|y| (x0..x0 + w).map(move |x| (x, y))).map(|(x, y)| ink(x, y)).collect();
        assert!(inks.iter().all(|c| [font::TEXT, 0x18].contains(c)), "{word}: something else on the plate");
        assert!(inks.contains(&0x18), "{word}: no word on the plate");
        for (x, y) in [(x0 - 1, y0), (x0 + w, y0), (x0, y0 - 1), (x0, y0 + 18)] {
            assert_ne!(ink(x, y), font::TEXT, "{word}: the plate runs past ({x}, {y})");
        }
    }
}
