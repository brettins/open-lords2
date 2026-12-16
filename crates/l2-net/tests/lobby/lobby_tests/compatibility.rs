#![allow(unused_imports)]
use super::*;
use super::joins_and_roster::*;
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
fn an_incompatible_peer_is_refused_with_every_reason_at_once() {
    let mut t = Table::new("Richard");
    let mut bad = hello(1);
    bad.engine = "lords2 0.0.9-other".to_string();
    bad.ruleset_hash = 1;

    let refused = t.join(1, bad, "Matilda");
    match refused {
        Err(LobbyError::Incompatible(reasons)) => {
            assert!(
                reasons.len() >= 2,
                "one reason per reconnect is a bad experience: {reasons:?}"
            );
            assert!(reasons.iter().any(|m| matches!(m, Mismatch::Engine { .. })));
            assert!(reasons.iter().any(|m| matches!(m, Mismatch::Ruleset { .. })));
        }
        other => panic!("expected an incompatibility, got {other:?}"),
    }
    assert_eq!(t.host.roster().len(), 1, "a refused peer must leave no trace");
}

/// A joiner cannot know the host's seed; `Start` carries it. Ablation: the
/// `Mismatch::Seed` arm of `on_join`'s filter.
#[test]
fn a_joiners_seed_is_the_hosts_to_choose() {
    let mut t = Table::new("Richard");
    let mut theirs = hello(1);
    theirs.seed = SEED ^ 1;
    assert!(t.join(1, theirs, "Matilda").is_ok());
    assert_eq!(t.host.roster().len(), 2);
}

/// #300: the rule fixes are the host's and reach a joiner in its first roster and in `Start`.
/// Ablation: `with_fixes`' assignment; `out.u64(self.fixes)` in `Roster::encode`.
#[test]
fn a_joiner_is_given_the_hosts_fixes_and_is_not_asked_for_its_own() {
    let mut t = Table::new("Richard");
    t.host = Lobby::host(hello(0), "Richard").unwrap().with_fixes(0x3FFF);
    assert!(t.join(1, hello(1), "Matilda").is_ok());
    assert_eq!(t.client(0).roster().fixes, 0x3FFF);
    let joiner = Lobby::join(hello(1), "Edmund").unwrap().with_fixes(0x15);
    assert_eq!(joiner.roster().fixes, 0, "a joiner has no say");

    let bytes = Canonical::bytes_of(&Message::Roster(t.host.roster().clone()));
    match decode_all::<Message>(&bytes).expect("round trip") {
        Message::Roster(back) => assert_eq!(&back, t.host.roster()),
        other => panic!("{other:?}"),
    }

    t.clients[0].1.set_ready(true).unwrap();
    t.pump();
    let start = t.host.start().expect("everyone is ready");
    assert_eq!(start.roster.fixes, 0x3FFF);
    t.pump();
    assert_eq!(t.client(0).started().map(|s| s.roster.fixes), Some(0x3FFF));
}
