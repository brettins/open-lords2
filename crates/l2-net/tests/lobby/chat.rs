//! C386: the room's chat is a star round the host.

use crate::{hello, Table};
use l2_net::{decode_all, Canonical, Chat, LobbyEvent, Message, PeerId, PlayerSlot, MAX_CHAT};

fn table() -> Table {
    let mut t = Table::new("Richard");
    for (peer, name) in [(1, "Matilda"), (2, "John")] {
        t.join(peer, hello(0), name).unwrap();
    }
    t
}

/// Ablation: `*p != peer` in `on_chat` (Matilda hears herself); the loop (John hears nothing);
/// `Chat { from, ..line }` (Matilda speaks as the host).
#[test]
fn the_host_passes_a_joiners_line_to_the_others_under_the_joiners_own_seat() {
    let mut t = table();
    let forged = Chat::new(PlayerSlot::new(0), "Hello").unwrap();
    let said = Chat { from: PlayerSlot::new(1), ..forged.clone() };
    assert_eq!(t.host.receive(PeerId(1), Message::Chat(forged)), Ok(LobbyEvent::Said(said.clone())));
    let out = t.host.next_outgoing().expect("one line");
    assert_eq!((out.to, out.message.clone()), (Some(PeerId(2)), Message::Chat(said.clone())));
    assert_eq!(t.host.next_outgoing(), None, "and to nobody else");
    assert_eq!(t.client_mut(1).receive(PeerId(0), out.message), Ok(LobbyEvent::Said(said)));
}

/// Ablation: `tell_seats` in `say` as one broadcast.
#[test]
fn the_hosts_line_goes_to_the_seated_only() {
    let mut t = table();
    let said = t.host.say("Hello").expect("the host has a seat");
    let out: Vec<_> = std::iter::from_fn(|| t.host.next_outgoing()).map(|o| (o.to, o.message)).collect();
    assert_eq!(out, [1, 2].map(|p| (Some(PeerId(p)), Message::Chat(said.clone()))));
    assert_eq!(t.host.say("  "), None);
}

/// Ablation: `ok_or(LobbyError::Unknown(peer))` in `slot_of` as slot 0.
#[test]
fn a_connection_with_no_seat_says_nothing() {
    let mut t = table();
    let line = Chat::new(PlayerSlot::new(1), "Hello").unwrap();
    assert!(t.host.receive(PeerId(9), Message::Chat(line)).is_err());
    assert_eq!(t.host.next_outgoing(), None);
}

/// Ablation: any of the three tests in `typed`; `Chat::new` in `decode`.
#[test]
fn a_line_the_field_could_not_have_made_is_refused_off_the_wire() {
    let from = PlayerSlot::new(1);
    let wire = |text: &str| {
        let bytes = Canonical::bytes_of(&Message::Chat(Chat { from, text: text.into() }));
        decode_all::<Message>(&bytes).is_ok()
    };
    // `Ç` (0x80) is two bytes in UTF-8 and one of the field's characters.
    assert!(wire("Hello, all.") && wire(&"\u{80}".repeat(MAX_CHAT)));
    assert!(!wire(""), "empty");
    assert!(!wire("   "), "blank");
    assert!(!wire(&"a".repeat(MAX_CHAT + 1)), "too long");
    assert!(!wire("a\nb"), "a control character");
}
