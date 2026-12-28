#![allow(unused_imports)]
use super::*;
use super::joins_and_roster::*;
use super::compatibility::*;
use super::codec_and_transport::*;
use super::*;
use common::{Order, ToySim};
use l2_net::{
    decode_all, frame, Advance, Canonical, Config, FrameReader, Hello, Lobby, LobbyError,
    LobbyEvent, Message, Mismatch, PeerId, PlayerSlot, Role, Roster, Session, TcpTransport, Tick,
    Transport, PROTOCOL_VERSION,
};

#[test]
fn readiness_travels_and_gates_the_start() {
    let mut t = Table::new("Richard");
    t.join(1, hello(1), "Matilda").unwrap();

    assert!(!t.host.roster().all_ready());
    assert!(t.host.start().is_err(), "starting on an unready lobby");

    t.clients[0].1.set_ready(true).unwrap();
    t.pump();

    assert!(t.host.roster().all_ready());
    assert!(
        t.client(0).roster().all_ready(),
        "the client must see its own readiness reflected back by the host"
    );

    let start = t.host.start().expect("everyone is ready");
    assert_eq!(start.seed, SEED);
    assert_eq!(start.roster.slots(), vec![PlayerSlot::new(0), PlayerSlot::new(1)]);

    t.pump();
    assert_eq!(t.client(0).started().map(|s| s.seed), Some(SEED));
    assert_eq!(t.client(0).started().unwrap().roster, start.roster);
}

#[test]
fn un_readying_takes_the_start_away_again() {
    let mut t = Table::new("Richard");
    t.join(1, hello(1), "Matilda").unwrap();
    t.clients[0].1.set_ready(true).unwrap();
    t.pump();
    assert!(t.host.roster().all_ready());

    t.clients[0].1.set_ready(false).unwrap();
    t.pump();
    assert!(!t.host.roster().all_ready());
    assert!(t.host.start().is_err());
}

/// Ablation: `free_shield` returning `wanted` unchecked gives both seats 3.
#[test]
fn a_held_shield_goes_to_the_lowest_free_and_start_carries_both() {
    let host = Lobby::host(hello(0), "Richard").unwrap().with_shield(3).with_unseated_gold(750);
    let mut t = Table { host, clients: Vec::new() };
    let mut client = Lobby::join(hello(1), "Matilda").unwrap().with_shield(3);
    client.greet().unwrap();
    let out = client.next_outgoing().unwrap();
    t.host.receive(PeerId(1), out.message).unwrap();
    t.clients.push((PeerId(1), client));
    t.clients[0].1.set_ready(true).unwrap();
    t.pump();
    let start = t.host.start().unwrap();
    let shields: Vec<u8> = start.roster.players.iter().map(|p| p.shield).collect();
    assert_eq!(shields, vec![3, 1], "FUN_00432FAB: a held colour is not taken twice");
    assert_eq!(start.unseated_gold, 750);
    t.pump();
    assert_eq!(t.client(0).started(), Some(&start));
}


/// C342. Ablations: the `Finished` arm of `Lobby::receive`; the `Unknown` refusal and
/// the `Seated` in `on_finished`.
#[test]
fn a_room_reopened_seats_the_last_games_players_and_answers_only_them() {
    let mut host = Lobby::host(hello(0), "Richard").unwrap().with_shield(2);
    host.seat_again(PeerId(4), PlayerSlot::new(3), "Matilda", 5);
    while host.next_outgoing().is_some() {}
    let p = host.roster().get(PlayerSlot::new(3)).expect("seated on the old slot").clone();
    assert_eq!((p.name.as_str(), p.shield, p.ready), ("Matilda", 5, false));

    let mut client = Lobby::join(hello(0), "Matilda").unwrap();
    client.ask_back();
    let ask = client.next_outgoing().expect("an ask").message;
    assert_eq!(ask, Message::Finished);
    assert!(host.receive(PeerId(9), ask.clone()).is_err(), "a stranger has no seat to come back to");
    assert!(host.next_outgoing().is_none());
    host.receive(PeerId(4), ask).unwrap();
    while let Some(out) = host.next_outgoing() {
        assert_eq!(out.to, Some(PeerId(4)));
        client.receive(PeerId(0), out.message).unwrap();
    }
    assert_eq!(client.me(), Some(PlayerSlot::new(3)));
    assert_eq!(client.roster(), host.roster());
}
