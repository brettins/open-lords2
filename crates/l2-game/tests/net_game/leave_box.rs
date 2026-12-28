//! #495, C257.

use crate::seats::assets;
use l2_game::game::Game;
use l2_game::input::Rect;
use l2_game::screen::{Ctx, Screen};
use l2_game::screens::leave::{LeaveScreen, BOX};
use l2_game::shell::Pen;
use l2_view::Canvas;

fn inked(hosting: bool) -> Option<(Vec<(i32, i32)>, Vec<Rect>)> {
    let assets = assets()?;
    let mut game = Game::new(1);
    (game.net.lockstep, game.net.hosting) = (true, hosting);
    let ctx = Ctx { game: &mut game, assets: &assets };
    let (mut bare, mut drawn) = (Canvas::screen(), Canvas::screen());
    let (x, y, cols, rows) = BOX;
    Pen::for_screen(&ctx).window(&mut bare, x, y, cols, rows, 1);
    LeaveScreen::new().draw(&ctx, &mut drawn);
    Some((bare.diff_pixels(&drawn), LeaveScreen::rects(&ctx)))
}

/// Ablations in `LeaveScreen::draw`: `pen.body` for `body_wrapped` (a joiner's "realm." runs
/// past x 400); `text_y +=` dropped (its two lines paint over each other);
/// `BOX`'s 9 rows and `ROWS_Y` 0xD8 (the host's text to y 214, buttons from 216).
#[test]
fn every_line_of_the_leave_box_stays_inside_the_parchment() {
    for hosting in [false, true] {
        let Some((ink, buttons)) = inked(hosting) else { l2_testkit::skip!("no install") };
        let (left, top) = (BOX.0 + 0x10, BOX.1 + 0x10);
        let (right, bottom) = (BOX.0 + BOX.2 * 16 - 0x10, BOX.1 + BOX.3 * 16 - 0x10);
        let out: Vec<_> = ink.iter().filter(|p| p.0 < left || p.0 >= right || p.1 < top || p.1 >= bottom).collect();
        assert!(out.is_empty(), "hosting {hosting}: {} pixels off the parchment, first {:?}", out.len(), out[0]);

        let text = ink.iter().filter(|p| p.1 < buttons[0].y).map(|p| p.1);
        let last = text.max().expect("the box says something");
        assert!(hosting || last >= BOX.1 + 0x38, "a joiner's third line is missing: text ends at y {last}");
        assert!(last + 8 < buttons[0].y, "hosting {hosting}: text to y {last} meets the buttons at {}", buttons[0].y);
    }
}
