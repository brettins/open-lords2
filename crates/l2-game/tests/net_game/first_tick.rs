//! #397: a connection that names a waiting player's seat in its first frame, read in the
//! call that accepts it, neither takes the seat nor costs its owner the realm.
use crate::kit::{self, Seat};
use crate::rejoin_tcp::{drop_seat, knock};
use crate::seats::assets;
use l2_game::game::Assets;
use l2_net::{Ack, Canonical, Message, PeerId, PlayerSlot, TcpTransport, Tick, TickPacket, Transport};

/// Two seats, the joiner dropped and waited for: the host has no other traffic, so the
/// connection's first frame is read in the call that accepts it.
fn waiting(assets: &Assets) -> (Vec<Seat>, u16, PlayerSlot, u8) {
    let (mut seats, port) = kit::game(assets, 2);
    let slot = seats[1].live().session.local_slot();
    let realm = seats[1].game.player;
    drop_seat(&mut seats, assets, 1);
    (seats, port, slot, realm)
}

/// One connection that sends `frames` the moment it connects, before the host polls.
fn knocker(port: u16, frames: &[Message]) -> TcpTransport {
    let mut raw = kit::raw(port);
    for frame in frames {
        raw.send(PeerId(0), &Canonical::bytes_of(frame)).expect("sent");
    }
    let _ = raw.flush();
    raw
}

fn refused(slot: PlayerSlot, at: u32) -> Message {
    let acks = vec![Ack { tick: Tick(at + 9), state_hash: 0 }];
    Message::Tick(TickPacket { tick: Tick(at + 3), from: slot, commands: Vec::new(), acks })
}

fn seat_is_kept(seats: &mut Vec<Seat>, assets: &Assets, port: u16, slot: PlayerSlot, realm: u8, hold: u32) {
    kit::run(seats, assets, hold);
    let host = &seats[0];
    assert!(host.game.net.halted.is_none(), "{:?}", host.game.net.halted);
    assert_eq!(host.game.net.waiting, vec!["Matilda".to_string()], "the host still waits for the player");
    assert!(host.live().session.retired().iter().all(|&(s, _)| s != slot), "the waiting seat was handed to the computer");
    assert!(host.game.kingdom.realms[realm as usize].is_human, "the waiting player's realm went to the computer");
    knock(seats, assets, Seat::joiner("Matilda", 1, port)).expect("the player is taken back on their own seat");
    let at = seats[0].tick();
    kit::until(seats, assets, "both run on", |s| s.iter().all(|x| x.tick() > at + 100));
    let t = kit::common_tick(seats);
    assert_eq!(seats[0].hash_at(t), seats.last().unwrap().hash_at(t), "the seats agree at {t:?}");
}

/// Ablation: `self.mark_joined()` after `transport.poll()` in `Live::exchange` (the frame
/// binds the connection to the waiting seat and the host stops waiting for that player).
#[test]
fn a_first_tick_naming_a_waiting_seat_does_not_take_it() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("first-take");
        let (mut seats, port, slot, realm) = waiting(&assets);
        let at = seats[0].tick();
        let ok = Message::Tick(TickPacket::empty(Tick(at + 3), slot));
        let _raw = knocker(port, &[ok]);
        seat_is_kept(&mut seats, &assets, port, slot, realm, 60);
    });
}

/// Ablation: the same call, with a tick the session refuses (the waiting player's realm goes to the computer).
#[test]
fn a_refused_first_tick_does_not_cost_the_waiting_player_the_realm() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("first-refused");
        let (mut seats, port, slot, realm) = waiting(&assets);
        let at = seats[0].tick();
        let _raw = knocker(port, &[refused(slot, at)]);
        seat_is_kept(&mut seats, &assets, port, slot, realm, 60);
    });
}

/// Ablation: the same call, then `Leaving` (the waiting seat is retired twice).
/// [V] The `Message::Leaving if self.is_seated(peer)` guard has no ablation: a stranger or a rejoiner is never in `peers`.
#[test]
fn a_leaving_after_a_first_tick_keeps_the_waiting_seat() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("first-leaving");
        let (mut seats, port, slot, realm) = waiting(&assets);
        let at = seats[0].tick();
        let ok = Message::Tick(TickPacket::empty(Tick(at + 3), slot));
        let _raw = knocker(port, &[ok, Message::Leaving]);
        seat_is_kept(&mut seats, &assets, port, slot, realm, 60);
    });
}

/// Ablation: `open.contains(&peer)` back into `Live::mark_joined` (a connection that
/// sends and closes within one poll is seated by its frame).
#[test]
fn a_connection_that_sends_and_closes_does_not_cost_the_waiting_player_the_realm() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("first-closed");
        let (mut seats, port, slot, realm) = waiting(&assets);
        let at = seats[0].tick();
        drop(knocker(port, &[refused(slot, at)]));
        seat_is_kept(&mut seats, &assets, port, slot, realm, 60);
    });
}
