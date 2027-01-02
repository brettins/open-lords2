//! `docs/netcode.md` D-3a, D-3b, D-5, D-12: two lobbies, one world.

use l2_game::game::Assets;
use l2_game::net::{self, NetGame};
use l2_game::setup::{SetupOptions, Settings};
use l2_game::Game;
use l2_kingdom::tables::Tables;
use l2_net::{
    decode_all, state_hash, Canonical, Lobby, LobbyError, Loopback, Message, PeerId,
    PlayerSlot, Quirks, Start, Transport,
};

pub const ENGLAND: usize = 0;
const WORLD_SEED: u64 = 0x1025_0417;

pub fn assets() -> Option<Assets> {
    let dir = l2_testkit::install_dir()?;
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    Some(Assets::load(&platform.vfs).expect("assets load"))
}

pub fn settings(quirks: Quirks) -> Settings {
    setup().settings(2, quirks)
}

/// England, three lords: two seats and one AI.
pub fn setup() -> net::Setup {
    let mut options = SetupOptions::new();
    options.set(l2_game::setup::option::NOBLES, 1);
    net::Setup { map: ENGLAND as u8, options }
}

/// The host and one client over `Loopback`, each lobby fed only bytes.
fn lobbies(host_fixes: Quirks) -> (Result<Start, LobbyError>, Option<Start>) {
    let tables = Tables::DEFAULT;
    let net = Loopback::with_peers(&[PeerId(0), PeerId(1)]);
    let (mut a, mut b) = (net.endpoint(PeerId(0)), net.endpoint(PeerId(1)));
    let (s0, s1) = (PlayerSlot::new(0), PlayerSlot::new(1));
    let h0 = net::hello(&tables, WORLD_SEED, s0);
    let h1 = net::hello(&tables, WORLD_SEED, s1);
    let host = Lobby::host(h0, "Richard").unwrap().with_shield(4).with_unseated_gold(333);
    let host = host.with_setup(setup().encode()).with_fixes(host_fixes.bits());
    let mut host = host;
    let mut client = Lobby::join(h1, "Matilda").unwrap().with_shield(4);
    client.greet().unwrap();
    let mut refused = None;
    for _ in 0..8 {
        while let Some(out) = client.next_outgoing() {
            a_send(&mut b, PeerId(0), &out.message);
        }
        while let Some((peer, bytes)) = a.poll() {
            if let Err(e) = host.receive(peer, decode_all::<Message>(&bytes).unwrap()) {
                refused = Some(e);
            }
        }
        if host.roster().len() == 2 && !host.roster().all_ready() {
            client.set_ready(true).unwrap();
        }
        while let Some(out) = host.next_outgoing() {
            a_send(&mut a, PeerId(1), &out.message);
        }
        while let Some((peer, bytes)) = b.poll() {
            let _ = client.receive(peer, decode_all::<Message>(&bytes).unwrap());
        }
        if host.roster().all_ready() && host.started().is_none() {
            host.start().unwrap();
        }
    }
    let theirs = client.started().cloned();
    match refused {
        Some(e) => (Err(e), theirs),
        None => (host.started().cloned().ok_or(LobbyError::WrongRole), theirs),
    }
}

fn a_send(from: &mut l2_net::Endpoint, to: PeerId, m: &Message) {
    from.send(to, &Canonical::bytes_of(m)).unwrap();
}

/// Each peer builds from its own copy of `Start`, under its own wall clock.
pub fn two_worlds(assets: &mut Assets) -> (Game, Game) {
    worlds_fixing(assets, Quirks::FAITHFUL)
}

fn worlds_fixing(assets: &mut Assets, host_fixes: Quirks) -> (Game, Game) {
    let (host, client) = lobbies(host_fixes);
    let (host, client) = (host.expect("the lobby starts"), client.expect("Start arrived"));
    assert_eq!(host, client);
    let mut build = |start: &Start, me: u8, clock: i64| {
        assets.wall_clock = Some(clock);
        let slot = PlayerSlot::new(me);
        let mut g = net::new_game(assets, start, slot, Tables::DEFAULT).expect("England builds");
        let origin = net::replay::Origin { start: start.clone() };
        g.net.origin = Some(Box::new(origin));
        g
    };
    (build(&host, 0, 1_000), build(&client, 1, 9_999_999))
}

/// Ablations: `new_game_seed`'s Start arm; `carry_chosen_gold`'s
/// `start.unseated_gold`; `humans: *people` in `scenario::build`.
#[test]
fn two_lobbies_over_loopback_build_one_world() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    let (a, b) = two_worlds(&mut assets);
    let (a, b) = (NetGame::new(a), NetGame::new(b));
    assert_eq!(state_hash(&a), state_hash(&b), "turn 0 differs between the peers");
    assert_eq!((a.game.player, b.game.player), (1, 2), "each peer drives its own seat");
    let realms = &a.game.kingdom.realms;
    assert!(realms[1].is_human && realms[2].is_human && !realms[3].is_human);
    assert_eq!((realms[1].shield_index, realms[2].shield_index), (4, 1), "D-3b");
    assert!(!realms[4].in_play);
    assert_eq!(realms[4].gold, 333, "an unseated realm holds the host's carried gold");
}

/// `Realms_AssignLords` (`0x0049CAAA`): a network game deals from `g_lordChoice` group 0 on every map
/// (`00490000.c:5871`); Scotland's own is group 1. C390. Ablation: `|| setup.multiplayer` in `assign_lords`.
#[test]
fn a_network_game_deals_the_same_lords_on_every_map() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let (start, _) = lobbies(Quirks::FAITHFUL);
    let start = start.expect("the lobby starts");
    for map in 0..4 {
        let start = Start { setup: net::Setup { map, ..setup() }.encode(), ..start.clone() };
        let g = net::new_game(&assets, &start, PlayerSlot::new(0), Tables::DEFAULT).expect("the map builds");
        let ai = &g.kingdom.realms[3];
        assert_eq!((ai.shield_index, ai.lord), (2, 1), "map {map}: shield 2's first lord is the Knight");
    }
}

/// A realm in the host's message that no game has is refused, not looked up. Ablation: the check in `resume::build`.
#[test]
fn a_continued_game_with_an_impossible_seat_is_refused() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let mut start = lobbies(Quirks::FAITHFUL).0.expect("the lobby starts");
    start.save = l2_game::save::encode(&Game::new(1));
    (start.roster.players[0].realm, start.roster.players[1].realm) = (1, 200);
    let why = net::new_game(&assets, &start, PlayerSlot::new(0), Tables::DEFAULT).err().map(|e| e.to_string());
    assert!(why.as_ref().is_some_and(|w| w.contains("a seat has a realm")), "{why:?}");
}

/// #300, D-12: every peer's world plays the fixes in the host's roster.
/// Ablation: `fixes(&start.roster)` in `net::new_game`.
#[test]
fn both_worlds_play_the_hosts_fixes() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    let mut chosen = Quirks::FAITHFUL;
    chosen.set_reproduced(l2_net::Quirk::HarvestIgnoresLabourCap, false);
    let (a, b) = worlds_fixing(&mut assets, chosen);
    assert_eq!(a.kingdom.options.quirks, chosen.online());
    assert_eq!(b.kingdom.options.quirks, chosen.online());
    let (a, b) = (NetGame::new(a), NetGame::new(b));
    assert_eq!(state_hash(&a), state_hash(&b));
}

/// Issue #15: a network world plays B109 fixed though both lobbies sent faithful.
/// Ablation: `.online()` in `net::fixes`.
#[test]
fn a_network_world_plays_the_online_fixes() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    let (a, b) = two_worlds(&mut assets);
    for g in [&a, &b] {
        let q = g.kingdom.options.quirks;
        assert_eq!(q, Quirks::FAITHFUL.online());
        assert!(q.is_fixed(l2_net::Quirk::SplitShortfallGoesUneaten));
    }
}
