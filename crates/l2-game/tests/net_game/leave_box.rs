//! #495, C257.

use crate::seats::assets;
use l2_game::game::Game;
use l2_game::input::Rect;
use l2_game::screen::{Ctx, Screen};
use l2_game::screens::leave::LeaveScreen;
use l2_game::shell::{Pen, BOX_SET};
use l2_view::Canvas;

struct Drawn {
    ink: Vec<(i32, i32)>,
    rows: Vec<Rect>,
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
    Pen::for_screen(&ctx).window(&mut bare, x, y, cols, rows, BOX_SET);
    LeaveScreen::new().draw(&ctx, &mut full);
    Some(Drawn { ink: bare.diff_pixels(&full), rows: LeaveScreen::rects(&ctx), window })
}

/// Ablations in `leave.rs`: `COLS` 0x10 (the words cross the edge); `INSET_DY` 0x30 (the list
/// meets the text); `FOOT` 0 (the list meets the bottom roll); in `draw`, the `heading`, the row's
/// `body` or the `system_frame` call dropped.
#[test]
fn the_leave_box_keeps_its_words_and_list_apart_and_on_the_parchment() {
    for hosting in [false, true] {
        let Some(d) = drawn(hosting) else { l2_testkit::skip!("no install") };
        let (x, y, cols, rows) = d.window;
        let (left, top, right, bottom) = (x + 0x10, y + 0x10, x + cols * 16 - 0x10, y + rows * 16 - 0x18);
        let out: Vec<_> = d.ink.iter().filter(|p| p.0 < left || p.0 >= right || p.1 < top || p.1 >= bottom).collect();
        assert!(out.is_empty(), "hosting {hosting}: {} pixels off the parchment, first {:?}", out.len(), out[0]);

        let row = |y: i32| d.ink.iter().filter(|p| p.1 == y).count() as i32;
        let list = (top..bottom).find(|&y| row(y) > cols * 16 / 2 + 0x40).expect("the list's top edge");
        assert!((list - 8..list).all(|y| row(y) == 0), "hosting {hosting}: text within 8 of the list at y {list}");

        let inked = |r: Rect| d.ink.iter().filter(|p| r.contains(p.0, p.1)).count();
        assert!(inked(Rect::new(left, top, 200, 0x1C)) > 300, "hosting {hosting}: no heading");
        for r in &d.rows {
            assert!(inked(Rect::new(r.x, r.y, 80, r.h)) > 100, "hosting {hosting}: no label at y {}", r.y);
            assert!(inked(Rect::new(r.x + r.w - 40, r.y, 32, r.h)) > 100, "hosting {hosting}: no arrow at y {}", r.y);
        }
    }
}

/// Ablation: `LABEL_DX` 0x50 in `leave.rs` (the host's "Save, then end the game" meets its arrow).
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
