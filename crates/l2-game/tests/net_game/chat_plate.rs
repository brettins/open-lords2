//! C386: `Chat_Frame` (`0x00420316`)'s plate over the map.

use crate::chat_room::{LONG, LONGEST};
use crate::seats::assets;
use l2_game::game::Assets;
use l2_game::net::chat::{self, Line, Talk, PLATE_Y, ROW};
use l2_game::screen::Ctx;
use l2_game::shell::Pen;
use l2_game::text::{FontMetrics, Metrics, NAME_MAX_TYPED};
use l2_game::Game;
use l2_view::Canvas;

const BEHIND: u8 = 0x77;

/// The rows the plate covers and the columns of anything not black on it.
fn plate(assets: &Assets, talk: &Talk) -> (i32, Vec<i32>) {
    let ctx = Ctx { game: &mut Game::new(1), assets };
    let mut c = Canvas::screen();
    c.clear(BEHIND);
    let below = chat::draw_plate(&mut c, &Pen::for_screen(&ctx), talk, 0, 480);
    let high = (0..480).filter(|y| c.at(0, *y) == 0).count() as i32;
    assert_eq!(below, if high == 0 { 0 } else { PLATE_Y + high }, "the row under it");
    for (i, _) in c.pixels.iter().enumerate().filter(|(_, &p)| p != BEHIND) {
        let (x, y) = ((i % 640) as i32, (i / 640) as i32);
        assert!(x < 480 && (PLATE_Y..PLATE_Y + high).contains(&y), "drawn off the plate at {x},{y}");
    }
    let ink = (0..c.pixels.len()).filter(|&i| ![0, BEHIND].contains(&c.pixels[i])).map(|i| (i % 640) as i32);
    (high, ink.collect())
}

fn heard(text: &str) -> Talk {
    let line = Line { name: LONG.into(), shield: 2, text: text.into() };
    let mut talk = Talk::default();
    talk.hear(line);
    talk
}

/// Ablations: `max(1)` in `draw_plate` (the plate is 16 high); `PLATE_Y`; `rows`' `width`.
#[test]
fn the_plate_is_the_originals_size_and_grows_for_the_longest_line() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let width = FontMetrics::of(&assets.shell).width(&LONGEST.chars().collect::<Vec<_>>());
    assert!(LONG.len() == NAME_MAX_TYPED && (chat::MAX_PIXELS - 30..chat::MAX_PIXELS).contains(&width), "{width}");
    assert_eq!(plate(&assets, &Talk::default()).0, 0, "nothing said, no plate");
    let (high, ink) = plate(&assets, &heard("Yes"));
    assert_eq!((PLATE_Y, high), (24, 32), "FUN_004B414A(0, 0x18, 0), g_spriteHeight = 0x20");
    let mut alone = Talk::default();
    (alone.typing, alone.left) = (Some(chat::field()), 1);
    assert_eq!(plate(&assets, &alone).0, 32, "the other player's row stays");
    assert!(ink.len() > 100);
    let mut both = heard(LONGEST);
    let mut field = chat::field();
    LONGEST.chars().for_each(|c| assert!(field.type_char(c, &FontMetrics::of(&assets.shell))));
    assert_eq!(field.text(), LONGEST, "the field takes all of it");
    both.typing = Some(field);
    let (high, ink) = plate(&assets, &both);
    assert_eq!(high, 3 * ROW, "two rows heard, one typed");
    assert!(ink.iter().max() < Some(&478));
}
