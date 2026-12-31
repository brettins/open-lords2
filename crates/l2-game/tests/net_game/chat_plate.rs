//! C386: `Chat_Frame` (`0x00420316`)'s lines over the map.

use crate::chat_room::{LONG, LONGEST};
use crate::seats::assets;
use l2_game::game::Assets;
use l2_game::net::chat::{self, Line, Talk, ROW, TOP};
use l2_game::screen::Ctx;
use l2_game::shell::{font, Pen};
use l2_game::text::{FontMetrics, Metrics, NAME_MAX_TYPED};
use l2_game::Game;
use l2_view::Canvas;

const BEHIND: u8 = 0x77;

/// The lines' height, the shadow's 2 rows included, and the columns of their white.
fn lines(assets: &Assets, talk: &Talk) -> (i32, Vec<i32>) {
    let ctx = Ctx { game: &mut Game::new(1), assets };
    let mut c = Canvas::screen();
    c.clear(BEHIND);
    let below = chat::draw_lines(&mut c, &Pen::for_screen(&ctx), talk, Some(2), (0, 480));
    let drawn: Vec<(i32, i32)> = (0..c.pixels.len()).filter(|&i| c.pixels[i] != BEHIND).map(|i| ((i % 640) as i32, (i / 640) as i32)).collect();
    let out: Vec<_> = drawn.iter().filter(|&&(x, y)| x >= 480 || !(TOP..below).contains(&y)).collect();
    assert!(out.is_empty(), "outside its rows, {TOP}..{below}: {out:?}");
    let high = (below - TOP).max(0);
    assert!(drawn.len() as i32 * 2 <= 480 * high, "no plate behind the text");
    let ink: Vec<_> = drawn.into_iter().filter(|&(x, y)| c.at(x as usize, y as usize) == font::DISABLED).collect();
    let ours = [Some(0), Some(font::DISABLED), l2_view::chrome::realm_pen(2)];
    for (x, y) in &ink {
        let round = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy)));
        assert!(round.into_iter().all(|(x, y)| ours.contains(&Some(c.at(x as usize, y as usize)))), "no black edge at {x},{y}");
    }
    (high, ink.into_iter().map(|(x, _)| x).collect())
}

fn heard(text: &str) -> Talk {
    let line = Line { name: LONG.into(), shield: 2, text: text.into() };
    let mut talk = Talk::default();
    talk.hear(line);
    talk
}

/// Ablations: `max(1)` in `draw_lines`; `TOP`; `rows`' `width`; a corner of `EDGES`; `TYPED_W`; `own`; a plate behind the text.
#[test]
fn the_lines_take_the_originals_rows_and_grow_for_the_longest() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let width = FontMetrics::of(&assets.shell).width(&LONGEST.chars().collect::<Vec<_>>());
    assert!(LONG.len() == NAME_MAX_TYPED && (chat::MAX_PIXELS - 30..chat::MAX_PIXELS).contains(&width), "{width}");
    assert_eq!(lines(&assets, &Talk::default()).0, 0, "nothing said, no lines");
    let (high, ink) = lines(&assets, &heard("Yes"));
    assert_eq!((TOP, high - 2), (24, 32), "FUN_004B414A(0, 0x18, 0), g_spriteHeight = 0x20");
    let mut alone = Talk::default();
    (alone.typing, alone.left) = (Some(chat::game_field()), 1);
    assert_eq!(lines(&assets, &alone).0 - 2, 32, "the other player's row stays");
    assert!(ink.len() > 100);
    let mut both = heard(LONGEST);
    let mut field = chat::game_field();
    LONGEST.chars().for_each(|c| assert!(field.type_char(c, &chat::metrics(&assets.shell))));
    assert_eq!(field.text(), LONGEST, "the field takes all of it");
    both.typing = Some(field);
    let (high, ink) = lines(&assets, &both);
    assert_eq!(high - 2, 3 * ROW, "two rows heard, one typed");
    assert!(ink.iter().max() < Some(&478));
    both.typing = Some(chat::game_field());
    let field = both.typing.as_mut().unwrap();
    (0..l2_net::MAX_CHAT).for_each(|_| drop(field.type_char('b', &chat::metrics(&assets.shell))));
    let n = field.text().len();
    while !field.caret_lit() {
        field.tick();
    }
    let right = lines(&assets, &both).1.into_iter().max();
    assert!(n > 45 && right < Some(478), "the widest line stays on the map: {n} letters, {right:?}");
    let empty = lines(&assets, &alone).1;
    assert!(empty.len() >= 36, "an empty line shows the shield's rim, and the caret when it is lit");
}
