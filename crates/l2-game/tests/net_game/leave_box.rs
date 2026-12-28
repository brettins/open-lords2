//! #495, C257.

use crate::seats::assets;
use l2_game::game::Game;
use l2_game::input::Rect;
use l2_game::screen::{Ctx, Screen};
use l2_game::screens::leave::LeaveScreen;
use l2_game::shell::Pen;
use l2_view::Canvas;

struct Drawn {
    ink: Vec<(i32, i32)>,
    buttons: Vec<Rect>,
    window: (i32, i32, i32, i32),
}

fn drawn(hosting: bool) -> Option<Drawn> {
    let assets = assets()?;
    let mut game = Game::new(1);
    (game.net.lockstep, game.net.hosting) = (true, hosting);
    let ctx = Ctx { game: &mut game, assets: &assets };
    let (mut bare, mut full) = (Canvas::screen(), Canvas::screen());
    let window = LeaveScreen::window(&ctx);
    let (x, y, cols, rows) = window;
    Pen::for_screen(&ctx).window(&mut bare, x, y, cols, rows, 1);
    LeaveScreen::new().draw(&ctx, &mut full);
    Some(Drawn { ink: bare.diff_pixels(&full), buttons: LeaveScreen::rects(&ctx), window })
}

/// Ablations in `leave.rs`: `COLS` 0x12 (the joiner's line leaves the parchment); `ITEMS_DY`
/// 0x40 (the text meets the first button); `FOOT` 0 (the last button meets the bottom roll).
#[test]
fn the_leave_box_keeps_its_words_and_buttons_apart_and_on_the_parchment() {
    for hosting in [false, true] {
        let Some(d) = drawn(hosting) else { l2_testkit::skip!("no install") };
        let (x, y, cols, rows) = d.window;
        let (left, top, right, bottom) = (x + 0x10, y + 0x10, x + cols * 16 - 0x10, y + rows * 16 - 0x10);
        let out: Vec<_> = d.ink.iter().filter(|p| p.0 < left || p.0 >= right || p.1 < top || p.1 >= bottom).collect();
        assert!(out.is_empty(), "hosting {hosting}: {} pixels off the parchment, first {:?}", out.len(), out[0]);

        let first = d.buttons[0].y;
        let last = d.ink.iter().filter(|p| p.1 < first).map(|p| p.1).max().expect("the box says something");
        assert!(last + 12 < first, "hosting {hosting}: text to y {last}, buttons from {first}");
    }
}

/// Ablation: `BUTTON_W` 0xC0 (the host's "Save, then end the game" crosses the frame).
#[test]
fn every_leave_button_holds_its_own_label() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    for hosting in [false, true] {
        let mut game = Game::new(1);
        (game.net.lockstep, game.net.hosting) = (true, hosting);
        let ctx = Ctx { game: &mut game, assets: &assets };
        let pen = Pen::for_screen(&ctx);
        for (c, r) in LeaveScreen::choices(&ctx).iter().zip(LeaveScreen::rects(&ctx)) {
            let w = pen.width_in(l2_game::shell::Face::Body, c.label());
            assert!(w + 8 <= r.w, "{}: {w} px in a {} px button", c.label(), r.w);
        }
    }
}
