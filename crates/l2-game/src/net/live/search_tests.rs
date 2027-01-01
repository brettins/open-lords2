use super::*;
use crate::net::start::hello;
use l2_net::{PeerId, PlayerSlot};
use std::time::Duration;

/// A host with this seat waiting for it, and the seat.
fn held() -> (TcpTransport, PeerId, Search) {
    let mut host = TcpTransport::listen("127.0.0.1:0").unwrap();
    let mut search = Search::new(vec![Way::Address(host.local_addr().unwrap().to_string())]);
    let peer = loop {
        search.pump(join);
        if let Some((peer, _)) = host.poll() {
            break peer;
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    host.send(peer, &Canonical::bytes_of(&Message::Held)).unwrap();
    while !search.is_held() {
        search.pump(join);
        let _ = host.flush();
        std::thread::sleep(Duration::from_millis(1));
    }
    (host, peer, search)
}

fn join() -> Join {
    let hello = hello(&l2_kingdom::tables::Tables::DEFAULT, 0, PlayerSlot::new(0));
    Join { hello, name: "John".into(), shield: 0, install: [1; 16] }
}

/// The host keeps the line open and says no more. Ablation: `*left == 0` in `listen`.
#[test]
fn a_host_that_falls_silent_is_given_up() {
    let (_host, _, mut search) = held();
    (0..=TIMEOUT).for_each(|_| assert!(matches!(search.pump(join), News::Nothing)));
    assert!(!search.is_held());
}

/// A host that kept this seat waiting for a long time and is lost is looked for afresh, so that the next
/// in line can take over. Ablation: `self.pumps = 0` on `Held`.
#[test]
fn a_host_lost_after_a_long_wait_is_looked_for_again() {
    let (mut host, peer, mut search) = held();
    for _ in 0..2 * TIMEOUT / 100 {
        host.send(peer, &Canonical::bytes_of(&Message::Held)).unwrap();
        (0..100).for_each(|_| assert!(matches!(search.pump(join), News::Nothing)));
        host.flush().unwrap();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(search.is_held());
    search.rounds = 1;
    host.send(peer, &Canonical::bytes_of(&Message::Held)).unwrap();
    host.flush().unwrap();
    for _ in 0..1000 {
        search.pump(join);
        std::thread::sleep(Duration::from_micros(50));
    }
    assert_eq!(search.rounds, 0, "a failed round from before this host answered still counts");
    host.disconnect(peer);
    while search.is_held() {
        search.pump(join);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(search.pumps < search.budget, "it gave up at once: {} of {}", search.pumps, search.budget);
}

/// Ablation: the `rejoining` loop in `Live::silent`.
#[test]
fn a_host_that_waits_tells_the_players_it_holds() {
    use super::super::{Live, BEAT};
    let mut game = crate::Game::new(1);
    game.seats = (0..2).map(|s| (PlayerSlot::new(s), s + 1)).collect();
    (game.net.hosting, game.net.me) = (true, Some(PlayerSlot::new(0)));
    let host = TcpTransport::listen("127.0.0.1:0").unwrap();
    let mut seat = TcpTransport::connect(host.local_addr().unwrap(), PeerId(0)).unwrap();
    let mut live = Live::new(host, &mut game, 1).expect("a seat");
    let late = PlayerSlot::new(1);
    let peer = loop {
        let _ = live.transport.poll();
        if let Some(&peer) = live.transport.peers().first() {
            break peer;
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    (live.waiting, live.rejoining) = (vec![late], vec![(peer, late)]);
    (0..BEAT).for_each(|_| live.silent(&mut game, &[late]));
    let _ = live.transport.flush();
    let heard = (0..500).find_map(|_| {
        std::thread::sleep(Duration::from_millis(1));
        seat.poll().filter(|(_, b)| matches!(decode_all::<Message>(b), Ok(Message::Held)))
    });
    assert!(heard.is_some());
}

/// While a new host settles, only the old host's return is told. Ablations: `welcome` on `Message::Back`; the
/// `may_give` in it.
#[test]
fn nobody_is_called_back_who_never_left() {
    use super::super::Live;
    let mut game = crate::Game::new(1);
    game.seats = (0..3).map(|s| (PlayerSlot::new(s), s + 1)).collect();
    game.net.me = Some(PlayerSlot::new(1));
    let mut live = Live::new(TcpTransport::empty(), &mut game, 1).expect("a seat");
    let mut told = |live: &mut Live, slot| {
        game.net.notice = None;
        live.from_host(&mut game, PeerId(0), Message::Back(PlayerSlot::new(slot)));
        game.net.notice.take().is_some_and(|n| n.0.ends_with("is back."))
    };
    live.takeover.settling = Some((PlayerSlot::new(0), 5));
    assert!(!told(&mut live, 2));
    assert!(told(&mut live, 0));
    live.takeover.settling = None;
    assert!(told(&mut live, 2), "dropped later");
}

/// A new host lost in its turn is named at once. Ablation: `settling = None` in `lose_host`.
#[test]
fn a_second_host_lost_soon_after_the_first_is_awaited_by_name() {
    use super::super::Live;
    let mut game = crate::Game::new(1);
    game.seats = (0..3).map(|s| (PlayerSlot::new(s), s + 1)).collect();
    game.net.me = Some(PlayerSlot::new(2));
    let mut live = Live::new(TcpTransport::empty(), &mut game, 1).expect("a seat");
    live.takeover.settling = Some((PlayerSlot::new(1), u32::MAX));
    live.takeover.ways = vec![Way::Address("127.0.0.1:1".into())];
    live.lose_host(&mut game, crate::net::live::HaltReason::Timeout, false);
    live.pump(&mut game);
    assert!(game.net.names_missing());
}
