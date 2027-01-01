//! C386: the room's chat field and window, driven through `Screen::handle`.

use crate::seats::assets;
use crate::lobby_room::{player, room};
use l2_game::game::Assets;
use l2_game::input::{Event, Key};
use l2_game::net::{chat, Request};
use l2_game::screen::{Ctx, Screen};
use l2_game::screens::lobby::{LobbyScreen, CHAT_SHOWN, CHAT_WINDOW};
use l2_game::shell::{Face, Pen};
use l2_game::text::{FontMetrics, Metrics};
use l2_game::Game;
use l2_net::MAX_CHAT;

pub const LONG: &str = crate::wait_box::LONG[0];
/// Within a letter or two of the 470 pixels the field takes.
pub const LONGEST: &str = "Please send me grain, iron and stone before winter comes";

fn joiner() -> Game {
    room(false, 1, vec![player(0, "Richard", true, true), player(1, "Matilda", false, false)])
}

fn send(s: &mut LobbyScreen, game: &mut Game, assets: &Assets, events: &[Event]) {
    for &e in events {
        s.handle(e, &mut Ctx { game: &mut *game, assets });
    }
}

const ENTER: Event = Event::KeyDown(Key::Enter);
const DOWN: Event = Event::KeyDown(Key::Down);

/// Ablations: the `if talking` Enter arm (Enter readies the player); `self.talk.focused = false`;
/// `focused |=` in `type_event`; the blank test in `Talk::send`; `self.field = chat::field()` in `send`.
#[test]
fn enter_sends_the_line_and_readies_nobody_until_an_arrow_picks_the_button() {
    let (mut game, assets) = (joiner(), Assets::placeholder());
    let mut s = LobbyScreen::new();
    s.update(&mut Ctx { game: &mut game, assets: &assets });
    let hi: Vec<Event> = "Hi all".chars().map(Event::Text).collect();
    send(&mut s, &mut game, &assets, &hi);
    send(&mut s, &mut game, &assets, &[ENTER, ENTER]);
    assert_eq!(game.net.chat.say, ["Hi all"], "once; the second Enter had an empty line");
    assert!(game.net.requests.is_empty(), "no button pressed");
    send(&mut s, &mut game, &assets, &[DOWN, ENTER]);
    assert_eq!(game.net.requests, [Request::Ready(true)]);
    send(&mut s, &mut game, &assets, &[Event::Text('x'), ENTER]);
    assert_eq!((game.net.chat.say.len(), game.net.requests.len()), (2, 1), "a letter takes the caret back");
}

/// Ablation: `link.me.is_some()` in `talk::open`.
#[test]
fn a_joiner_the_host_has_not_seated_has_no_field() {
    let (mut game, assets) = (joiner(), Assets::placeholder());
    game.net.me = None;
    let mut s = LobbyScreen::new();
    s.update(&mut Ctx { game: &mut game, assets: &assets });
    send(&mut s, &mut game, &assets, &[Event::Text('x'), ENTER]);
    assert!(game.net.chat.say.is_empty() && !s.talking(&game.net));
}

/// Ablations: in `chat::last`, `rows` for its tail and `last` for its return; the `width` cut in `chat::rows`.
#[test]
fn the_longest_lines_stay_inside_the_chat_window() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let mut game = joiner();
    let mut picture = |lines: &[&str]| {
        game.net.chat.log = lines.iter().map(|t| chat::Line { name: LONG.into(), shield: 3, text: t.to_string() }).collect();
        let mut s = LobbyScreen::new();
        let mut c = l2_view::Canvas::screen();
        s.update(&mut Ctx { game: &mut game, assets: &assets });
        s.draw(&Ctx { game: &mut game, assets: &assets }, &mut c);
        c
    };
    let bare = picture(&[]);
    let solid = "W".repeat(64);
    let (x, y, cols, _) = CHAT_WINDOW;
    let log = (x + 8..x + cols * 16 - 8, y + 15..y + 15 + 14 * CHAT_SHOWN as i32);
    for text in [LONGEST, solid.as_str()] {
        let full = picture(&[text; chat::RING]);
        let mut changed = 0;
        for i in (0..full.pixels.len()).filter(|&i| full.pixels[i] != bare.pixels[i]) {
            let (px, py) = ((i % 640) as i32, (i / 640) as i32);
            assert!(log.0.contains(&px) && log.1.contains(&py), "{text}: a pixel at {px},{py}");
            changed += 1;
        }
        assert!(changed > 500, "{text}: {changed} pixels drawn");
    }
    let cut = picture(&[solid.as_str(), "Yes", "No"]);
    assert!(cut.pixels == picture(&["Yes", "No"]).pixels, "the end of a line whose start is gone");
}

/// Ablation: the word cut in `chat::rows` (`FUN_0040328E`'s wrap prints nothing of a word wider than the row).
#[test]
fn a_word_wider_than_a_row_is_shown_whole() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let ctx = Ctx { game: &mut Game::new(1), assets: &assets };
    let pen = Pen::for_screen(&ctx);
    let line = chat::Line { name: LONG.into(), shield: 1, text: "W".repeat(64) };
    let rows = chat::rows(&FontMetrics(assets.shell.face(Face::Body)), &line, 300 - 15);
    assert_eq!(rows.iter().map(|r| r.text.matches('W').count()).sum::<usize>(), 65, "{rows:?}");
    assert!(rows.iter().all(|r| pen.body_width(&r.text) <= 300), "{rows:?}");
    assert_eq!(rows.iter().filter(|r| r.shield.is_some()).count(), 1, "the colour on the first row only");
}

/// Ablation: `format!(" {c}")` in `chat::rows` as `c.to_string()` (99 empty rows).
#[test]
fn no_line_a_peer_can_send_runs_down_the_map() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let (body, small, plain) = (assets.shell.face(Face::Body), assets.shell.face(Face::Small), chat::Plain(&assets.shell));
    let faces: [(&dyn Metrics, [i32; 2]); 3] =
        [(&FontMetrics(body), [449, 569]), (&FontMetrics(small), [449, 569]), (&plain, [chat::WIDTH - 11; 2])];
    for (m, widths) in faces {
        for c in ('!'..='\u{ff}').filter(|c| !c.is_whitespace()) {
            for (text, n) in [(c.to_string().repeat(MAX_CHAT), MAX_CHAT), (format!("x{}{}", " ".repeat(30), c.to_string().repeat(33)), 33)] {
                for width in widths {
                    let line = chat::Line { name: "\u{1}".into(), shield: 1, text: text.clone() };
                    let rows = chat::rows(m, &line, width);
                    let shown = rows.iter().map(|r| r.text.matches(c).count()).sum::<usize>();
                    let own = [':', 'x'].iter().filter(|&&o| o == c && (o == ':' || n == 33)).count();
                    assert!(rows.len() <= 12 && shown == n + own, "{c:?} {width}: {shown} in {} rows", rows.len());
                }
            }
        }
    }
}
