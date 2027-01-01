//! A joiner quicker to build the world than the host: its first ticks wait for the host's session.

use crate::seats::setup;
use l2_game::net::{self, Driver};
use l2_kingdom::{tables::Tables, Quirks};
use l2_net::{Canonical, Message, PeerId, PlayerSlot, Tick, TickPacket, Transport};
use std::time::{Duration, Instant};

fn within(what: &str, mut done: impl FnMut() -> bool) {
    let t0 = Instant::now();
    while !done() {
        assert!(t0.elapsed() < Duration::from_secs(10), "never: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Seen in five copies on one machine: the host threw a joiner's first three ticks away and the game
/// stood still until `TIMEOUT`. Ablation: the `started` arm in `Driver::pump`.
#[test]
fn a_tick_sent_before_the_host_has_its_world_is_kept() {
    let hello = || net::hello(&Tables::DEFAULT, 1, PlayerSlot::new(0));
    let mut host = Driver::host(crate::loopback::ANY_PORT, hello(), "Richard", 1, &setup().encode(), 0, Quirks::default()).unwrap();
    let mut joiner = Driver::join_via(&format!("127.0.0.1:{}", host.local_addr().unwrap().port()), None, hello(), "John", 2).unwrap();
    within("both in the room", || {
        host.pump().unwrap();
        joiner.pump().unwrap();
        joiner.me().is_some()
    });
    joiner.set_ready(true).unwrap();
    within("ready", || {
        host.pump().unwrap();
        joiner.pump().unwrap();
        host.roster().players.iter().any(|p| !p.is_host && p.ready)
    });
    host.start().unwrap();
    within("told", || joiner.pump().unwrap().is_some());
    let slot = joiner.me().unwrap();
    let mut early = joiner.into_transport().unwrap();
    early.send(PeerId(0), &Canonical::bytes_of(&Message::Tick(TickPacket::empty(Tick(0), slot)))).unwrap();
    early.flush().unwrap();
    std::thread::sleep(Duration::from_millis(100));
    // `net::lobby` pumps once more in the call that starts the game.
    host.pump().unwrap();
    let mut session = host.into_transport().unwrap();
    within("the tick", || session.poll().is_some());
}
