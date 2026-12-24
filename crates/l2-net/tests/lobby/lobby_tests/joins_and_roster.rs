#![allow(unused_imports)]
use super::*;
use super::compatibility::*;
use super::readiness::*;
use super::codec_and_transport::*;
use super::*;
use common::{Order, ToySim};
use l2_net::{
    decode_all, frame, Advance, Canonical, Config, FrameReader, Hello, Lobby, LobbyError,
    LobbyEvent, Message, Mismatch, PeerId, PlayerSlot, Role, Roster, Session, TcpTransport, Tick,
    Transport, PROTOCOL_VERSION,
};

#[test]
fn a_host_occupies_its_own_slot_and_is_ready_by_definition() {
    let lobby = Lobby::host(hello(0), "Richard").unwrap();
    assert_eq!(lobby.role(), Role::Host);
    assert_eq!(lobby.roster().len(), 1);
    let host = &lobby.roster().players[0];
    assert_eq!(host.slot, PlayerSlot::new(0));
    assert_eq!(host.name, "Richard");
    assert!(host.is_host);
    assert!(host.ready, "a host waiting on itself would never start");
    assert!(!lobby.roster().all_ready(), "one player is not a game");
}

#[test]
fn a_client_that_joins_appears_on_both_sides() {
    let mut t = Table::new("Richard");
    assert_eq!(t.join(1, hello(1), "Matilda"), Ok(LobbyEvent::Joined(PlayerSlot::new(1))));

    assert_eq!(t.host.roster().len(), 2);
    assert_eq!(
        t.host.roster(),
        t.client(0).roster(),
        "the host's view is the only view, so both must match exactly"
    );
    let joiner = t.host.roster().get(PlayerSlot::new(1)).unwrap();
    assert_eq!(joiner.name, "Matilda");
    assert!(!joiner.ready, "a joiner is not ready until it says so");
    assert!(!joiner.is_host);
}

#[test]
fn the_roster_is_slot_ordered_whatever_order_players_arrived_in() {
    let mut t = Table::new("Richard");
    t.join(1, hello(4), "Eleanor").unwrap();
    t.join(2, hello(3), "Geoffrey").unwrap();
    t.join(3, hello(1), "Matilda").unwrap();

    let slots = t.host.roster().slots();
    assert_eq!(
        slots,
        vec![
            PlayerSlot::new(0),
            PlayerSlot::new(1),
            PlayerSlot::new(3),
            PlayerSlot::new(4)
        ],
        "arrival order must not survive into the slot list"
    );
    let mut sorted = slots.clone();
    sorted.sort_by_key(|s| s.index());
    assert_eq!(slots, sorted);

    for i in 0..3 {
        assert_eq!(t.client(i).roster().slots(), slots);
    }
}

#[test]
fn two_players_cannot_share_a_name_or_a_slot() {
    let mut t = Table::new("Richard");
    t.join(1, hello(1), "Matilda").unwrap();

    assert!(matches!(
        t.join(2, hello(2), "Matilda"),
        Err(LobbyError::BadName(_))
    ));
    assert_eq!(t.host.roster().len(), 2);

    assert_eq!(t.join(3, hello(1), "Eleanor"), Ok(LobbyEvent::Joined(PlayerSlot::new(2))));
    assert_eq!(t.host.roster().slots().len(), 3);
}

#[test]
fn a_full_game_refuses_the_next_arrival() {
    let mut t = Table::new("Richard");
    for i in 1..l2_net::MAX_PLAYERS as u8 {
        t.join(i as u32, hello(i), &format!("player{i}")).unwrap();
    }
    assert_eq!(t.host.roster().len(), l2_net::MAX_PLAYERS);
    assert_eq!(t.join(99, hello(0), "latecomer"), Err(LobbyError::Full));
    assert_eq!(t.host.roster().len(), l2_net::MAX_PLAYERS);
}

fn answers_to(t: &mut Table, peer: u32, name: &str) -> Vec<Message> {
    let mut client = Lobby::join(hello(2), name).unwrap();
    client.greet().unwrap();
    let join = client.next_outgoing().expect("a greeting").message;
    let _ = t.host.receive(PeerId(peer), join);
    std::iter::from_fn(|| t.host.next_outgoing()).filter(|o| o.to == Some(PeerId(peer))).map(|o| o.message).collect()
}

/// #123. Ablation: `NoSeat::Name` or `NoSeat::Full` back to `Refused(Vec::new())` in `on_join`.
#[test]
fn a_taken_name_or_a_full_game_is_answered_with_its_reason() {
    let mut t = Table::new("Richard");
    t.join(1, hello(1), "Matilda").unwrap();
    assert_eq!(answers_to(&mut t, 2, "Matilda"), vec![Message::NoSeat(l2_net::NoSeat::Name)]);
    for i in 2..l2_net::MAX_PLAYERS as u8 {
        t.join(i as u32, hello(i), &format!("player{i}")).unwrap();
    }
    assert_eq!(answers_to(&mut t, 99, "latecomer"), vec![Message::NoSeat(l2_net::NoSeat::Full)]);
}

#[test]
fn claiming_the_hosts_slot_reseats_rather_than_refuses() {
    let mut t = Table::new("Richard");
    assert_eq!(
        t.join(1, hello(0), "Matilda"),
        Ok(LobbyEvent::Joined(PlayerSlot::new(1))),
        "the host holds slot 0, so the joiner takes the next free one"
    );
    assert_eq!(t.host.roster().slots(), vec![PlayerSlot::new(0), PlayerSlot::new(1)]);
    assert_eq!(t.host.roster().get(PlayerSlot::new(0)).unwrap().name, "Richard");
    assert_eq!(t.host.roster().get(PlayerSlot::new(1)).unwrap().name, "Matilda");

    let mut bad = hello(0);
    bad.ruleset_hash = 999;
    assert!(matches!(t.join(2, bad, "Eleanor"), Err(LobbyError::Incompatible(_))));
}

#[test]
fn a_player_who_drops_leaves_the_roster() {
    let mut t = Table::new("Richard");
    t.join(1, hello(1), "Matilda").unwrap();
    t.join(2, hello(2), "Eleanor").unwrap();
    assert_eq!(t.host.roster().len(), 3);

    assert_eq!(t.host.peer_left(PeerId(1)), LobbyEvent::Left(PlayerSlot::new(1)));
    assert_eq!(t.host.roster().slots(), vec![PlayerSlot::new(0), PlayerSlot::new(2)]);
    assert_eq!(
        t.host.peer_left(PeerId(1)),
        LobbyEvent::Nothing,
        "leaving twice is not an event"
    );
}


/// #365. Ablation: the `renumbered` call in `on_join`; the `Seated` push; the client's `Seated` arm.
#[test]
fn a_held_default_name_is_renumbered_and_the_joiner_finds_its_seat() {
    let default = format!("{:<20}", "Player1");
    let mut t = Table { host: Lobby::host(hello(0), default.as_str()).unwrap().with_numbered("Player"), clients: Vec::new() };
    t.join(1, hello(1), &default).unwrap();
    t.join(2, hello(2), &default).unwrap();
    let names: Vec<&str> = t.host.roster().players.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, [default.as_str(), &format!("{:<20}", "Player2"), &format!("{:<20}", "Player3")]);
    assert_eq!(t.client(0).me(), Some(PlayerSlot::new(1)));
    assert_eq!(t.client(1).me(), Some(PlayerSlot::new(2)));
    assert_eq!(t.host.me(), Some(PlayerSlot::new(0)));
}

/// #365. Ablation: the `stem != numbered` or `stem.len() == bare.len()` test in `renumbered`; `trim_end` in `holds`.
#[test]
fn any_other_held_name_is_still_refused() {
    let mut t = Table { host: Lobby::host(hello(0), "Knight7").unwrap().with_numbered("Player"), clients: Vec::new() };
    assert_eq!(answers_to(&mut t, 2, "Knight7"), vec![Message::NoSeat(l2_net::NoSeat::Name)]);
    let mut t = Table { host: Lobby::host(hello(0), "Player").unwrap().with_numbered("Player"), clients: Vec::new() };
    assert_eq!(answers_to(&mut t, 2, "Player  "), vec![Message::NoSeat(l2_net::NoSeat::Name)]);
}

/// #172. Ablation: the `AlreadySeated` test in `on_join`.
#[test]
fn one_connection_holds_one_seat() {
    let mut t = Table::new("Richard");
    t.join(1, hello(1), "Matilda").unwrap();
    for (i, name) in ["Eleanor", "Geoffrey", "John"].into_iter().enumerate() {
        let join = Message::Join(l2_net::Join { hello: hello(2 + i as u8), name: name.into(), shield: 0, install: [0; 16] });
        assert_eq!(t.host.receive(PeerId(1), join), Err(LobbyError::AlreadySeated(PlayerSlot::new(1))));
    }
    assert_eq!(t.host.roster().slots(), vec![PlayerSlot::new(0), PlayerSlot::new(1)]);
    t.host.peer_left(PeerId(1));
    assert_eq!(t.join(1, hello(1), "Matilda"), Ok(LobbyEvent::Joined(PlayerSlot::new(1))), "a seat freed is a seat to take");
}
