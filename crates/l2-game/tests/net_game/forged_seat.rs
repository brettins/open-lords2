//! #28: a connection the lobby never seated sends a tick packet as the host's seat,
//! and a protocol halt, after Start. The host ignores both and every seat plays on.
//! Real TCP on 127.0.0.1.

use crate::kit::{self, Seat};
use crate::seats::assets;
use l2_net::{Canonical, HaltReason, Message, PeerId, TcpTransport, Tick, TickPacket, Transport};
use std::time::Duration;

/// Ablations: the `live.strangers` filter in `Live::new` (the host receives its own
/// seat's packet and halts every seat); `if self.is_seated(peer)` on the `Halt` arm.
#[test]
fn an_unseated_connection_cannot_send_as_the_host() {
    kit::big_stack(forged);
}

fn forged() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("forged");
    let (host, port) = kit::host(&assets);
    let addr = format!("127.0.0.1:{port}").parse().unwrap();
    let mut raw = TcpTransport::connect_timeout(addr, PeerId(0), Duration::from_secs(3)).expect("a connection");
    let mut seats = vec![host, Seat::joiner("Matilda", 1, port)];
    kit::start(&mut seats, &assets, 2);
    kit::run(&mut seats, &assets, 80);
    let me = seats[0].live().session.local_slot();
    let at = seats[0].tick();
    for t in at..at + 8 {
        let packet = TickPacket { tick: Tick(t + 3), from: me, commands: Vec::new(), acks: Vec::new() };
        raw.send(PeerId(0), &Canonical::bytes_of(&Message::Tick(packet))).expect("sent");
    }
    let halt = Message::Halt(HaltReason::Protocol { detail: "forged".into() });
    raw.send(PeerId(0), &Canonical::bytes_of(&halt)).expect("sent");
    let _ = raw.flush();
    kit::until(&mut seats, &assets, "both seats run on", |s| s.iter().all(|seat| seat.tick() > at + 200));
    for (i, seat) in seats.iter().enumerate() {
        assert!(seat.game.net.halted.is_none(), "seat {i} halted: {:?}", seat.game.net.halted);
    }
    let t = kit::common_tick(&seats);
    assert_eq!(seats[0].hash_at(t), seats[1].hash_at(t), "the seats agree at {t:?}");
}
