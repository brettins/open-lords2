//! C386: `Chat_Frame` (`0x00420316`)'s lines at the foot of the map.

use crate::chat_room::{LONG, LONGEST};
use crate::seats::assets;
use l2_game::game::Assets;
use l2_game::net::chat::{self, typed_rows, Line, Place, Plain, Talk, FOOT, OPEN_ROWS, ROW, TYPED_W, WIDTH};
use l2_game::screen::Ctx;
use l2_game::shell::Pen;
use l2_game::text::{Metrics, NAME_MAX_TYPED};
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
    chat::draw_lines(&mut c, &Pen::for_screen(&ctx), talk, INK, Place { left: 0, foot: FOOT, over_box: false });
    let at = |x: i32, y: i32| c.at(x as usize, y as usize);
    let drawn: Vec<(i32, i32)> = (0..640 * 480).map(|i| (i % 640, i / 640)).filter(|&(x, y)| at(x, y) != BEHIND).collect();
    let typed = talk.typing.as_ref().map_or(0, |f| typed_rows(&Plain(&assets.shell), &f.text(), 0, TYPED_W).rows.len() as i32 - 1);
    let top = FOOT - 24 - ROW * (typed + if talk.typing.is_some() { OPEN_ROWS } else { chat::ROWS } as i32);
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

/// Ablations: `ROWS`; `OPEN_ROWS`; `more` in `draw_lines`; `rows`' `width`; `last` in `draw_lines`; `RING` in `Talk::hear`; `MAX_CHAT` in `game_field`.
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
        (0..=l2_net::MAX_CHAT).for_each(|_| {
            field.type_char(c, &m);
        });
        assert_eq!(field.text().len(), l2_net::MAX_CHAT);
        talk.typing = Some(field);
        ink(&assets, &talk);
    }
}

/// Ablations: `cut` in `draw_lines` as `None`; the dots; `s.len() < newest.len()`; `end.pop()`; `FOOT - place.foot`.
#[test]
fn a_long_message_over_a_box_shows_who_sent_it() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let long = format!("{LONGEST} {LONGEST} {LONGEST}");
    let drawn = |texts: &[&str], foot| {
        let ctx = Ctx { game: &mut Game::new(1), assets: &assets };
        let mut c = Canvas::new(640, 480);
        chat::draw_lines(&mut c, &Pen::for_screen(&ctx), &heard(texts), INK, Place { left: 0, foot, over_box: true });
        c.pixels
    };
    for foot in [chat::FOOT, chat::PAUSED_FOOT] {
        let shield = l2_view::chrome::realm_pen(2).unwrap();
        let pixels = drawn(&["Yes", &long], foot);
        assert!(pixels.contains(&shield), "foot {foot}");
    }
    let (m, long) = (Plain(&assets.shell), "m".repeat(190));
    let said: Vec<_> = heard(&["Yes", &long]).heard.iter().flat_map(|h| chat::rows(&m, &h.line, 200)).collect();
    let cut = chat::newest_from_its_start(&m, &said, 2, 200).expect("cut");
    assert!(cut[0].shield.is_some() && cut[1].text.ends_with("..."), "{cut:?}");
    assert!(m.width(&cut[1].text.chars().collect::<Vec<_>>()) <= 200, "the dots fit: {cut:?}");
    assert_eq!(chat::newest_from_its_start(&m, &said[..1], 1, 200), None, "a short one is whole");
}

/// Ablations: `word` in `typed_rows`; `c == ' '`'s branch (a space starts a row); `width` in it; the `caret` row; `i > starts`.
#[test]
fn a_long_line_wraps_between_words_and_keeps_every_character() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let m = Plain(&assets.shell);
    let long = format!("{LONGEST}, because  the baron took my last two fields {}", "W".repeat(70));
    let n = long.chars().count();
    let all = typed_rows(&m, &long, n, TYPED_W);
    assert_eq!(all.rows.concat(), long);
    let w = |s: &str| m.width(&s.trim_end().chars().collect::<Vec<_>>());
    assert!(all.rows.iter().all(|r| w(r) <= TYPED_W), "{:?}", all.rows);
    assert!(all.rows[0].ends_with(' ') && all.rows[1].ends_with(' ') && !all.rows[1].starts_with(' '), "{:?}", all.rows);
    assert_eq!(all.caret, (all.rows.len() - 1, w(all.rows.last().unwrap())));
    let second = all.rows[0].chars().count();
    assert_eq!(typed_rows(&m, &long, second, TYPED_W).caret, (1, 0));
    assert_eq!(typed_rows(&m, &long, second - 1, TYPED_W).caret.0, 0);
    assert_eq!(typed_rows(&m, "", 0, TYPED_W).rows, [""]);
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
