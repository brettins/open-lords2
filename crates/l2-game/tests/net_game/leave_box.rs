//! #495, C257.

use crate::seats::assets;
use l2_game::game::Game;
use l2_game::input::Rect;
use l2_game::screen::{Ctx, Screen};
use l2_game::screens::choice_box::ChoiceBox;
use l2_game::screens::leave::LeaveScreen;
use l2_game::shell::{font, Pen, BOX_SET};
use l2_view::Canvas;

pub fn keeps_its_words_and_list_apart(screen: &mut dyn Screen, ctx: &Ctx, layout: &ChoiceBox, lines: i32, who: &str) {
    let (mut bare, mut full) = (Canvas::screen(), Canvas::screen());
    let (x, y, cols, rows) = layout.window();
    Pen::for_screen(ctx).window(&mut bare, x, y, cols, rows, BOX_SET);
    screen.draw(ctx, &mut full);
    let ink = bare.diff_pixels(&full);
    let (left, top, right, bottom) = (x + 0x10, y + 0x10, x + cols * 16 - 0x10, y + rows * 16 - 0x18);
    let out: Vec<_> = ink.iter().filter(|p| p.0 < left || p.0 >= right || p.1 < top || p.1 >= bottom).collect();
    assert!(out.is_empty(), "{who}: {} pixels off the parchment, first {:?}", out.len(), out[0]);

    let list = layout.list().y;
    assert!(ink.iter().all(|p| !(list - 8..list).contains(&p.1)), "{who}: text within 8 of the list at y {list}");
    assert!(full.pixels.iter().all(|&p| p != font::HIGHLIGHT), "{who}: red ink");

    let inked = |r: Rect| ink.iter().filter(|p| r.contains(p.0, p.1)).count();
    assert!(inked(Rect::new(left, top, 200, 0x1C)) > 300, "{who}: no heading");
    let names = layout.names_box();
    let (text_y, step) = names.map_or((y + 0x30, Pen::for_screen(ctx).line_step()), |b| (b.y + 8, 20));
    for i in 0..lines {
        let row = Rect::new(left + 0x10, text_y + i * step, 0x120, 16);
        assert!(inked(row) > 60, "{who}: line {i} of the text is not drawn");
    }
    if let Some(b) = names {
        assert!(inked(Rect::new(b.x + b.w - 8, b.y + 1, 7, b.h - 2)) == 0, "{who}: a name meets the box's edge");
        assert!(inked(Rect::new(b.x, b.y, b.w, 1)) as i32 > b.w / 2, "{who}: the names have no box");
    }
    for r in layout.rects() {
        assert!(inked(Rect::new(r.x, r.y, 80, r.h)) > 100, "{who}: no label at y {}", r.y);
        assert!(inked(Rect::new(r.x + r.w - 40, r.y, 32, r.h)) > 100, "{who}: no arrow at y {}", r.y);
    }
    // C359: unpressed parchment is 0x14..=0x1F, pressed 0x12..=0x14; 0x12 and 0x13 count pressed pixels.
    let dark = |r: Rect| {
        let at = |x: i32, y: i32| full.pixels[y as usize * full.width + x as usize];
        (r.y..r.y + r.h).flat_map(|y| (r.x..r.x + r.w).map(move |x| (x, y))).filter(|&(x, y)| matches!(at(x, y), 0x12 | 0x13)).count() as i32
    };
    let rows: Vec<Rect> = (0..layout.rects().len()).map(|i| layout.row(i)).collect();
    assert!(dark(rows[0]) > rows[0].w * rows[0].h / 4, "{who}: the chosen row is not pressed in");
    assert!(rows[1..].iter().all(|&r| dark(r) < 40), "{who}: a row not chosen is pressed in: {:?}", rows.iter().map(|&r| dark(r)).collect::<Vec<_>>());
    let count = |y: i32, ink: u8| (rows[0].x..rows[0].x + rows[0].w).filter(|&x| full.pixels[y as usize * full.width + x as usize] == ink).count() as i32;
    let (top, foot) = (rows[0].y, rows[0].y + rows[0].h - 1);
    assert_eq!((top - 4..=top).chain(foot..=foot + 4).map(|y| count(y, font::TEXT)).sum::<i32>(), 0, "{who}: a black line round the chosen row");
    assert!(count(top, 0x10) >= rows[0].w - 1, "{who}: the chosen row has no recess edge");
}

/// Ablations in `choice_box.rs`: `COLS` 0x10 (the words cross the edge); `GAP` 0 (the list
/// meets the text); `FOOT` 0 (the list meets the bottom roll); in `draw`, the `heading`, the text's
/// `body`, the `remap_rect`, the chosen row's `inset`, the row's `body` or the `system_frame` call
/// dropped, or its ink `HIGHLIGHT`.
#[test]
fn the_leave_box_keeps_its_words_and_list_apart_and_on_the_parchment() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    for hosting in [false, true] {
        let mut game = Game::new(1);
        (game.net.lockstep, game.net.hosting) = (true, hosting);
        let ctx = Ctx { game: &mut game, assets: &assets };
        let layout = LeaveScreen::layout(&ctx);
        keeps_its_words_and_list_apart(&mut LeaveScreen::new(), &ctx, &layout, 1, &format!("hosting {hosting}"));
    }
}

/// Ablation: `LABEL_DX` 0x50 in `choice_box.rs` (the host's "Save, then end the game" meets its arrow).
#[test]
fn every_leave_label_stops_short_of_its_arrow() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    for hosting in [false, true] {
        let mut game = Game::new(1);
        (game.net.lockstep, game.net.hosting) = (true, hosting);
        let ctx = Ctx { game: &mut game, assets: &assets };
        let pen = Pen::for_screen(&ctx);
        for (c, r) in LeaveScreen::choices(&ctx).iter().zip(LeaveScreen::rects(&ctx)) {
            let w = pen.width_in(l2_game::shell::Face::Body, c.label());
            assert!(w + 8 <= r.w - 40, "{}: {w} px, arrow at {}", c.label(), r.w - 40);
        }
    }
}

/// C359. Ablation: `PRESSED_BY` 0 in `choice_box.rs`.
#[test]
fn the_chosen_rows_words_go_down_and_right() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let mut game = Game::new(1);
    let ctx = Ctx { game: &mut game, assets: &assets };
    let layout = LeaveScreen::layout(&ctx);
    let words = |selected: usize| {
        let mut c = Canvas::screen();
        layout.draw(&ctx, &mut c, "", &["Leave", "Back"], selected);
        let r = layout.rects()[0];
        let all = (r.y..r.y + r.h).flat_map(|y| (r.x..r.x + 80).map(move |x| (x, y)));
        all.filter(|&(x, y)| c.pixels[y as usize * c.width + x as usize] == font::TEXT).collect::<Vec<_>>()
    };
    let moved: Vec<_> = words(1).iter().map(|&(x, y)| (x + 1, y + 1)).collect();
    assert!(moved.len() > 60);
    assert_eq!(words(0), moved);
}
