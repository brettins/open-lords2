//! #48: a network game on a custom map, over TCP on 127.0.0.1. The host's `.l2map`
//! travels in `Start::setup`; each peer loads it at its own slot.

use crate::seats::{assets, setup};
use l2_game::game::custom_maps::{self, CustomMap};
use l2_game::game::Assets;
use l2_game::net::{self, Driver, Identity, NetGame, Phase, Request};
use l2_game::Game;
use l2_kingdom::tables::Tables;
use l2_net::state_hash;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(20);

fn fixture(name: &str) -> Option<(String, Vec<u8>)> {
    let path = l2_testkit::fixtures_dir()?.join("l2map").join(name);
    Some((name.to_string(), std::fs::read(path).ok()?))
}

/// The install's assets with these fixture maps added, in this order.
fn assets_with(maps: &[&str]) -> Option<Assets> {
    let mut a = assets()?;
    let files: Option<Vec<_>> = maps.iter().map(|m| fixture(m)).collect();
    assert!(a.add_custom_maps(files?).is_empty());
    Some(a)
}

fn venice(a: &Assets) -> &CustomMap {
    a.custom_maps().iter().find(|m| m.name == "Venice").expect("Venice is loaded")
}

fn run(mut game: Game, mut assets: Assets, port: Option<mpsc::Sender<u16>>) -> Result<(Game, Assets), String> {
    assets.wall_clock = Some(if port.is_some() { 1_000 } else { 9_999_999 });
    let mut driver: Option<Driver> = None;
    let mut port = port;
    let (mut readied, mut started) = (false, false);
    let t0 = Instant::now();
    while t0.elapsed() < PATIENCE {
        if let Some(world) = net::service_adopting(&mut driver, &mut game, &mut assets, Tables::DEFAULT) {
            return Ok((world, assets));
        }
        if let Phase::Failed(why) = &game.net.phase {
            return Err(why.clone());
        }
        if let (Some(tx), Some(d)) = (&port, &driver) {
            tx.send(d.local_addr().unwrap().port()).unwrap();
            port = None;
        }
        let link = &mut game.net;
        if link.phase == Phase::Lobby && !link.hosting && !readied {
            link.requests.push(Request::Ready(true));
            readied = true;
        }
        if link.hosting && link.roster.all_ready() && !started {
            link.requests.push(Request::Start);
            started = true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Err("timed out".into())
}

type Peer = Result<(Game, Assets), String>;

/// The host plays Venice from its own maps; the client starts with `client_maps`.
fn two_peers(tag: &'static str, client_maps: &'static [&'static str]) -> Option<(Peer, Peer)> {
    assets_with(&["Venice.l2map"])?;
    let (tx, rx) = mpsc::channel();
    let host = std::thread::spawn(move || {
        let _scope = crate::kit::scope(&format!("{tag}-host"));
        let a = assets_with(&["Venice.l2map"]).unwrap();
        let v = venice(&a);
        let mut game = Game::new(1);
        let mut s = setup();
        s.map = v.slot as u8;
        game.net.identity = Some(Identity { name: "Richard".into(), shield: 4, setup: s, map_file: Some(v.bytes.clone()) });
        game.net.requests.push(Request::Host { addr: crate::loopback::ANY_PORT });
        run(game, a, Some(tx))
    });
    let port = rx.recv_timeout(PATIENCE).expect("the host listens");
    let client = std::thread::spawn(move || {
        let _scope = crate::kit::scope(tag);
        let a = assets_with(client_maps).unwrap();
        let mut game = Game::new(1);
        let address = format!("127.0.0.1:{port}");
        game.net.identity = Some(Identity { name: "Matilda".into(), shield: 2, setup: setup(), map_file: None });
        game.net.requests.push(Request::Join { address });
        run(game, a, None)
    });
    let client = client.join().unwrap();
    Some((host.join().unwrap(), client))
}

fn one_world((host, host_assets): &(Game, Assets), (client, client_assets): &(Game, Assets)) {
    let (h, c) = (venice(host_assets), venice(client_assets));
    assert_eq!(h.id, c.id, "the same file on both peers");
    assert_eq!((host.map_slot, client.map_slot), (h.slot, c.slot), "each plays its own slot for it");
    assert_eq!(host.custom_map, client.custom_map);
    assert_eq!(client.kingdom.county_count, 8, "Venice has eight counties");
    assert_eq!(client_assets.shell.text(100, c.slot * 20 + 1), "Murano");
    let (a, b) = (NetGame::new(host.clone()), NetGame::new(client.clone()));
    assert_eq!(state_hash(&a), state_hash(&b), "turn 0 differs between the peers");
}

#[test]
fn a_client_without_the_map_receives_it_and_builds_the_hosts_world() {
    let Some((host, client)) = two_peers("custom-map-receives", &[]) else {
        l2_testkit::skip!("no install, or no $LORDS2_FIXTURES/l2map");
    };
    let (host, client) = (host.expect("the host's world"), client.expect("the client's world"));
    assert_eq!(client.1.custom_maps().len(), 1, "the received map is the client's only custom map");
    one_world(&host, &client);
}

/// The received map stays in the client's own folder, so a restarted seat still has it.
#[test]
fn a_received_map_is_kept_in_the_clients_maps_folder() {
    let Some((host, _)) = two_peers("custom-map-kept", &[]) else {
        l2_testkit::skip!("no install, or no $LORDS2_FIXTURES/l2map");
    };
    let id = venice(&host.expect("the host's world").1).id;
    let dir = std::env::temp_dir().join(format!("l2-c260-custom-map-kept-{}", std::process::id())).join("maps");
    let kept = custom_maps::read_dir(&dir);
    assert_eq!(kept.len(), 1, "{dir:?}");
    assert_eq!(custom_maps::id_of(&kept[0].1), id);
    assert_eq!(kept[0].0, "Venice.l2map");
    let host_dir = dir.parent().unwrap().parent().unwrap().join(format!("l2-c260-custom-map-kept-host-{}", std::process::id()));
    assert!(custom_maps::read_dir(&host_dir.join("maps")).is_empty(), "the host had the map and keeps no copy");
}

#[test]
fn a_client_holding_the_map_at_another_slot_plays_it_there() {
    let Some((host, client)) = two_peers("custom-map-holds", &["Austira.l2map", "Venice.l2map"]) else {
        l2_testkit::skip!("no install, or no $LORDS2_FIXTURES/l2map");
    };
    let (host, client) = (host.expect("the host's world"), client.expect("the client's world"));
    assert_eq!(client.1.custom_maps().len(), 2, "no second copy of Venice");
    assert_ne!(host.0.map_slot, client.0.map_slot, "Austria sorts ahead of Venice on the client");
    one_world(&host, &client);
}

#[test]
fn the_setup_carries_the_file_after_the_options() {
    let s = setup();
    assert_eq!(net::Setup::map_file(&s.encode()), None);
    let wire = s.encode_with(Some(&[7, 8, 9]));
    assert_eq!(net::Setup::decode(&wire), Some(s));
    assert_eq!(net::Setup::map_file(&wire), Some(&[7u8, 8, 9][..]));
    assert_eq!(custom_maps::id_of(&[7, 8, 9]), l2_net::hash::xxhash64(&[7, 8, 9], 0));
}
