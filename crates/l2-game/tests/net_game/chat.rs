//! C386: chat between three seats over TCP on 127.0.0.1, in the room and in a game.

use crate::kit::{self, Seat};
use crate::seats::assets;
use l2_game::game::Assets;
use l2_game::net::chat::{Line, HEARD_LIFE};
use l2_net::{Canonical, Chat, Message, PeerId, PlayerSlot, Transport};
use std::time::{Duration, Instant};

fn line(name: &str, shield: u8, text: &str) -> Line {
    Line { name: name.into(), shield, text: text.into() }
}

/// Pumps the room, which `kit::until` would play.
fn room_until(seats: &mut [Seat], assets: &Assets, what: &str, done: impl Fn(&[Seat]) -> bool) {
    let t0 = Instant::now();
    while !done(seats) {
        assert!(t0.elapsed() < kit::PATIENCE, "never: {what}");
        seats.iter_mut().for_each(|s| s.pump(assets));
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Ablations: `self.heard.extend` in `Driver::say` (the sender sees nothing); `chat::in_room` in `net::lobby`;
/// `world.net.chat = Default::default()` in `started`.
#[test]
fn the_room_shows_every_seat_every_line_and_the_game_starts_with_none() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("chat-room");
        let (host, port) = kit::host(&assets);
        let mut seats = vec![host, Seat::joiner("Matilda", 1, port), Seat::joiner("John", 2, port)];
        room_until(&mut seats, &assets, "three seats", |s| s.iter().all(|s| s.game.net.roster.len() == 3 && s.game.net.me.is_some()));
        let named = |s: &Seat, name: &str| s.game.net.roster.players.iter().find(|p| p.name == name).unwrap().shield;
        let (richard, matilda) = (named(&seats[0], "Richard"), named(&seats[0], "Matilda"));
        seats[1].game.net.chat.send("Hello");
        room_until(&mut seats, &assets, "Matilda's line", |s| s.iter().all(|s| s.game.net.chat.log.len() == 1));
        seats[0].game.net.chat.send("Ready");
        room_until(&mut seats, &assets, "the host's line", |s| s.iter().all(|s| s.game.net.chat.log.len() == 2));
        for s in &seats {
            assert_eq!(s.game.net.chat.log, [line("Matilda", matilda, "Hello"), line("Richard", richard, "Ready")]);
        }
        kit::start(&mut seats, &assets, 3);
        assert!(seats.iter().all(|s| s.game.net.chat.log.is_empty()), "NetCmd_ReadStartGame clears it");
    });
}

/// Ablation: `link.chat = Default::default()` in `link::lobby`.
#[test]
fn a_rooms_lines_do_not_follow_a_player_out_of_it() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("chat-leave");
    let (host, port) = kit::host(&assets);
    let mut seats = vec![host, Seat::joiner("Matilda", 1, port)];
    room_until(&mut seats, &assets, "two seats", |s| s[1].game.net.me.is_some());
    seats[1].game.net.chat.send("Hello");
    room_until(&mut seats, &assets, "her line", |s| s.iter().all(|s| s.game.net.chat.log.len() == 1));
    seats[1].game.net.requests.push(l2_game::net::Request::Leave);
    seats[1].pump(&assets);
    assert!(seats[1].game.net.chat.log.is_empty());
}

/// Ablations: `self.say(game)` in `Live::pump`; `send_but` in `pass_on` (John hears nothing);
/// `super::super::chat::hear` in `pass_on` (the host hears nothing) and in `say` (the sender sees nothing).
#[test]
fn a_line_in_a_game_reaches_the_others_and_leaves_the_worlds_alike() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("chat-game");
        let (host, port) = kit::host(&assets);
        let mut raw = kit::raw(port);
        let mut seats = vec![host, Seat::joiner("Matilda", 1, port), Seat::joiner("John", 2, port)];
        kit::start(&mut seats, &assets, 3);
        kit::run(&mut seats, &assets, 80);
        let forged = Message::Chat(Chat::new(PlayerSlot::new(0), "Forged").unwrap());
        raw.send(PeerId(0), &Canonical::bytes_of(&forged)).expect("sent");
        let _ = raw.flush();
        seats[1].game.net.chat.send("Shall we attack the baron?");
        let heard = |s: &Seat| s.game.net.chat.heard.last().map(|h| (h.line.name.clone(), h.line.text.clone()));
        let says = |name: &str, text: &str| Some((name.to_string(), text.to_string()));
        kit::until(&mut seats, &assets, "Matilda's line", |s| {
            [0, 2].iter().all(|&i| heard(&s[i]) == says("Matilda", "Shall we attack the baron?"))
        });
        assert_eq!(heard(&seats[1]), says("Matilda", "Shall we attack the baron?"), "the sender's own");
        assert_eq!(seats[2].game.net.chat.heard[0].left, HEARD_LIFE, "2000 frames");
        seats[0].game.net.chat.send("Yes");
        kit::until(&mut seats, &assets, "the host's line", |s| [1, 2].iter().all(|&i| heard(&s[i]) == says("Richard", "Yes")));
        kit::run(&mut seats, &assets, 200);
        for s in &seats {
            assert_eq!(s.game.net.chat.heard.len(), 2, "an unseated connection is not heard, and nobody hears a line twice");
        }
        let t = kit::common_tick(&seats);
        let hashes: Vec<_> = seats.iter().map(|s| s.hash_at(t)).collect();
        assert!(hashes[0].is_some() && hashes.iter().all(|h| *h == hashes[0]), "{hashes:?} at {t:?}");
    });
}
