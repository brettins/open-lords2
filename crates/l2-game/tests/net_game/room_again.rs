//! #360, C342: after a network game its players are in the room again and can start another.
//! Real TCP on 127.0.0.1, the real lobby, pumped as the app pumps them.

use crate::kit::{self, Seat};
use crate::seats::assets;
use l2_game::game::Assets;
use l2_game::net::{Phase, Resume};
use l2_game::screens::leave::Leaving;
use l2_kingdom::tables::Tables;
use std::time::{Duration, Instant};

fn pump_until(seats: &mut [Seat], assets: &Assets, what: &str, done: impl Fn(&[Seat]) -> bool) {
    let t0 = Instant::now();
    while !done(seats) {
        assert!(t0.elapsed() < Duration::from_secs(20), "never: {what}");
        seats.iter_mut().for_each(|s| s.pump(assets));
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn names(s: &Seat) -> Vec<&str> {
    s.game.net.roster.players.iter().map(|p| p.name.as_str()).collect()
}

/// The host ends the game; `back` of the joiners take the stopped box's way to the room.
fn end_for_everyone(seats: &mut [Seat], assets: &Assets, back: &[usize]) {
    seats[0].game.leaving = Some(Leaving::ToRoom);
    pump_until(seats, assets, "the joiners are told", |s| s[1..].iter().all(|j| j.game.net.room));
    assert!(seats[0].live.is_none() && seats[0].driver.is_some(), "the host's session became the room");
    for &i in back {
        seats[i].game.leaving = Some(Leaving::ToRoom);
    }
}

/// Ablations: `seat_again`'s `ready: false` (the host could start without them); `Lobby::on_finished`'s
/// `Seated` (a joiner that read the box first never learns its seat); the seed's `next_u64` in
/// `net::end::to_the_room` (the second game deals the first one again).
#[test]
fn the_players_go_back_to_the_room_and_start_another_game() {
    kit::big_stack(another_game);
}

fn another_game() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("again");
    let (mut seats, _) = kit::game(&assets, 3);
    let start = |s: &Seat| s.game.net.origin.as_ref().expect("played from Start").start.clone();
    let first = start(&seats[0]);
    let shields = |r: &l2_net::Roster| r.players.iter().map(|p| (p.slot, p.shield)).collect::<Vec<_>>();
    end_for_everyone(&mut seats, &assets, &[1, 2]);
    pump_until(&mut seats, &assets, "all in the room", |s| s.iter().all(|x| x.live.is_none() && x.game.net.me.is_some()));
    for s in &seats {
        assert_eq!(names(s), ["Richard", "Matilda", "John"]);
        let r = &s.game.net.roster;
        assert_eq!(shields(r), shields(&first.roster), "each keeps seat and shield");
        assert_eq!(r.players.iter().filter(|p| p.ready).count(), 1, "only the host is ready");
        assert!(!s.game.net.lockstep && s.game.net.halted.is_none() && s.game.net.phase == Phase::Lobby);
    }

    kit::start(&mut seats, &assets, 3);
    let second = start(&seats[0]);
    assert_eq!((second.setup, second.save), (first.setup, first.save), "the same map and options");
    assert_ne!(second.seed, first.seed);
    kit::until(&mut seats, &assets, "the second game runs", |s| s.iter().all(|x| x.tick() > 300));
    let t = kit::common_tick(&seats);
    assert!(seats[0].hash_at(t).is_some());
    assert!(seats.iter().all(|s| s.hash_at(t) == seats[0].hash_at(t)), "the seats disagree at {t:?}");
    assert_eq!(seats.iter().map(|s| s.live().session.divergences()).sum::<u32>(), 0);
}

/// Matilda continues alone, John comes back, and Eleanor, new, joins the same port.
/// Ablations: `peer_left`'s broadcast in the reopened room (Matilda stays in it);
/// the listener carried by `Mates::transport` (nobody new can join).
#[test]
fn a_player_who_does_not_come_back_leaves_the_room_and_a_new_one_can_join_it() {
    kit::big_stack(who_comes_back);
}

fn who_comes_back() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("again-who");
    let (mut seats, port) = kit::game(&assets, 3);
    end_for_everyone(&mut seats, &assets, &[2]);
    let matilda = &mut seats[1];
    matilda.live = None;
    l2_game::net::continue_alone(&mut matilda.game);
    seats.remove(1);
    pump_until(&mut seats, &assets, "John is back", |s| s[1].game.net.me.is_some() && names(&s[0]) == ["Richard", "John"]);
    seats.push(Seat::joiner("Eleanor", 7, port));
    pump_until(&mut seats, &assets, "Eleanor is in", |s| s.iter().all(|x| x.game.net.me.is_some() && x.game.net.roster.len() == 3));
    kit::start(&mut seats, &assets, 3);
    kit::until(&mut seats, &assets, "they play", |s| s.iter().all(|x| x.tick() > 60));
}

/// The host closes the room before the joiner answers its box.
/// Ablation: `Driver::pump`'s "The host has left" for a client.
#[test]
fn a_joiner_that_comes_back_to_a_closed_room_is_told() {
    kit::big_stack(closed_room);
}

fn closed_room() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("again-closed");
    let (mut seats, _) = kit::game(&assets, 2);
    end_for_everyone(&mut seats, &assets, &[]);
    seats[0].driver = None;
    seats[1].game.leaving = Some(Leaving::ToRoom);
    pump_until(&mut seats[1..], &assets, "told", |s| matches!(&s[0].game.net.phase, Phase::Failed(w) if w == "The host has left the game."));
}

/// A continued game's next one is new, on the save's own map.
/// Ablation: `identity.setup.map = game.map_slot` in `net::end::to_the_room`.
#[test]
fn a_continued_games_room_offers_a_new_game_on_the_same_map() {
    kit::big_stack(after_a_save);
}

fn after_a_save() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("again-save");
    let (first, _) = kit::game(&assets, 2);
    let bytes = l2_game::save::encode(&first[0].game);
    drop(first);
    let saved = l2_game::save::decode(&bytes, Tables::DEFAULT).expect("the save reads");
    let (mut host, port) = kit::host_of(&assets, Some(Resume::of(&saved, bytes)));
    // The lobby's save picker names no map (`LobbyScreen::picked`).
    host.game.net.identity.as_mut().unwrap().setup.map = saved.map_slot as u8 + 1;
    let mut seats = vec![host, Seat::joiner("Matilda", 1, port)];
    pump_until(&mut seats, &assets, "both seated", |s| s[0].game.net.roster.len() == 2);
    let roster = seats[0].game.net.roster.clone();
    for (p, r) in roster.players.iter().zip(&roster.saved) {
        seats[0].game.net.requests.push(l2_game::net::Request::Assign { slot: p.slot, realm: r.realm });
    }
    kit::start(&mut seats, &assets, 2);
    kit::run(&mut seats, &assets, 40);
    end_for_everyone(&mut seats, &assets, &[1]);
    pump_until(&mut seats, &assets, "both back", |s| s.iter().all(|x| x.game.net.me.is_some()));
    assert!(seats.iter().all(|s| s.game.net.roster.saved.is_empty()), "the save is not offered again");
    kit::start(&mut seats, &assets, 2);
    assert!(seats.iter().all(|s| s.game.map_slot == saved.map_slot));
}
