//! C386: `Chat_Frame` (`0x00420316`)'s lines at the foot of the map.

use crate::chat_room::{LONG, LONGEST};
use crate::seats::assets;
use l2_game::game::Assets;
use l2_game::net::chat::{self, Line, Plain, Talk, FOOT, ROW, WIDTH};
use l2_game::screen::Ctx;
use l2_game::shell::Pen;
use l2_game::text::NAME_MAX_TYPED;
use l2_game::turn_clock;
use l2_game::Game;
use l2_view::Canvas;

const BEHIND: u8 = 0x77;
const INK: u8 = 0x66;

/// The pixels in the ink, after the checks every picture must pass.
fn ink(assets: &Assets, talk: &Talk) -> Vec<(i32, i32)> {
    let ctx = Ctx { game: &mut Game::new(1), assets };
    let mut c = Canvas::screen();
    c.clear(BEHIND);
    chat::draw_lines(&mut c, &Pen::for_screen(&ctx), talk, INK, (0, FOOT));
    let at = |x: i32, y: i32| c.at(x as usize, y as usize);
    let drawn: Vec<(i32, i32)> = (0..640 * 480).map(|i| (i % 640, i / 640)).filter(|&(x, y)| at(x, y) != BEHIND).collect();
    let top = FOOT - 24 - ROW * 8;
    let out: Vec<_> = drawn.iter().filter(|&&(x, y)| x >= turn_clock::FRAME_X || !(top..FOOT).contains(&y)).collect();
    assert!(out.is_empty(), "outside its place: {out:?}");
    let ours = [0, INK, l2_view::chrome::realm_pen(2).unwrap()];
    let ink: Vec<_> = drawn.iter().copied().filter(|&(x, y)| at(x, y) == INK).collect();
    for &(x, y) in &ink {
        let round = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy)));
        assert!(round.into_iter().all(|(x, y)| ours.contains(&at(x, y))), "no black edge at {x},{y}");
        assert!(at(x + 2, y + 2) != BEHIND, "no shadow at {x},{y}");
    }
    for (x, y) in drawn.into_iter().filter(|&(x, y)| at(x, y) == 0) {
        assert!((-1..=2).any(|dy| (-1..=2).any(|dx| at(x - dx, y - dy) == INK)), "a plate at {x},{y}");
    }
    ink
}

fn heard(texts: &[&str]) -> Talk {
    let mut talk = Talk::default();
    texts.iter().for_each(|t| talk.hear(Line { name: LONG.into(), shield: 2, text: t.to_string() }));
    talk
}

fn top(ink: &[(i32, i32)]) -> i32 {
    ink.iter().map(|p| p.1).min().unwrap()
}

/// Ablations: `RULE`'s `fill_rect`; the caret's; `SAY`'s `draw`; `APART`; a corner or the shadow of `EDGES`; a plate.
#[test]
fn an_empty_line_looks_like_a_place_to_type() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    assert!(ink(&assets, &Talk::default()).is_empty(), "nothing said, nothing drawn");
    let hello = ink(&assets, &heard(&["Yes"]));
    let mut talk = heard(&["Yes"]);
    talk.typing = Some(chat::game_field());
    let both = ink(&assets, &talk);
    let typed: Vec<_> = both.iter().copied().filter(|p| !hello.contains(p)).collect();
    assert_eq!(both.len(), typed.len() + hello.len(), "the message keeps its place");
    let foot = hello.iter().map(|p| p.1).max().unwrap();
    assert!(top(&typed) >= foot + 7, "set apart: {} under {foot}", top(&typed));
    let rule = typed.iter().map(|p| p.1).max().unwrap();
    assert_eq!(typed.iter().filter(|p| p.1 == rule).count() as i32, WIDTH, "a rule across the field");
    let caret = typed.iter().filter(|p| p.1 < rule && p.0 >= 30).count();
    assert_eq!(caret, 22, "two wide, eleven high");
    assert!(typed.iter().filter(|p| p.1 < rule && p.0 < 30).count() > 20, "Say:");
}

/// Ablations: `ROWS`; `rows`' `width`; `TYPED_W`; `last` in `draw_lines`; `RING` in `Talk::hear`.
#[test]
fn the_longest_lines_stack_up_from_the_foot_and_stay_inside() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let m = Plain(&assets.shell);
    assert_eq!(LONG.len(), NAME_MAX_TYPED);
    let one = top(&ink(&assets, &heard(&[LONGEST])));
    assert_eq!(top(&ink(&assets, &heard(&["Yes", LONGEST]))), one - ROW, "the newest lowest, one row each");
    let wide = "W".repeat(64);
    for c in '!'..='~' {
        ink(&assets, &heard(&[&c.to_string().repeat(64)]));
    }
    let mut talk = heard(&[wide.as_str(); 9]);
    assert_eq!(talk.heard.len(), chat::RING);
    talk.typing = Some(chat::game_field());
    let field = talk.typing.as_mut().unwrap();
    LONGEST.chars().for_each(|c| assert!(field.type_char(c, &m)));
    assert_eq!(field.text(), LONGEST, "the field takes all of it");
    ink(&assets, &talk);
    for c in ['b', 'm', 'w'] {
        let mut field = chat::game_field();
        (0..l2_net::MAX_CHAT).for_each(|_| {
            field.type_char(c, &m);
        });
        talk.typing = Some(field);
        ink(&assets, &talk);
    }
}

/// `Fnt_8.pl8` has no accented letters. Ablations: `Plain::face` as `Face::Eight`; its 5 rows.
#[test]
fn an_accented_letter_shows_and_stands_on_the_line() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    // Code page 437's e acute.
    let accent = '\u{82}';
    let foot = |t: &str| {
        let (with, without) = (ink(&assets, &heard(&[&format!("I{t}")])), ink(&assets, &heard(&["I"])));
        with.into_iter().filter(|p| !without.contains(p)).map(|p| p.1).max()
    };
    assert_eq!(foot(&accent.to_string()), foot("e"));
    assert!(foot("e").is_some());
}
