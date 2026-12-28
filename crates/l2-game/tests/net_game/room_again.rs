//! #360, C342: after a network game its players are in the room again and can start another.
//! Real TCP on 127.0.0.1, the real lobby, pumped as the app pumps them.

use crate::kit::{self, Seat};
use crate::seats::assets;
use l2_game::game::Assets;
use l2_game::net::{Phase, Resume};
use l2_game::screens::leave::Leaving;
use l2_kingdom::tables::Tables;
use l2_kingdom::{Quirk, Quirks};
use l2_net::{decode_all, Message, Transport};

/// The host ends the game; `back` of the joiners take the stopped box's way to the room.
fn end_for_everyone(seats: &mut [Seat], assets: &Assets, back: &[usize]) {
    seats[0].game.leaving = Some(Leaving::ToRoom);
    kit::until(seats, assets, "the joiners are told", |s| s[1..].iter().all(|j| j.game.net.room));
    assert!(seats[0].live.is_none() && seats[0].driver.is_some(), "the host's session became the room");
    for &i in back {
        seats[i].game.leaving = Some(Leaving::ToRoom);
    }
}

/// Ablations: `Lobby::seat`'s `ready: false` (the host could start without them); in
/// `net::end::to_the_room` the seed's `next_u64` (the second game deals the first one again) and
/// the host's fixes, gold and zoom; `d.installs` in `Driver::reopen` (nobody dropped could come back);
/// `strangers` from every open connection in `Live::new` (the outsider hears the second game).
#[test]
fn the_players_go_back_to_the_room_and_start_another_game() {
    kit::big_stack(another_game);
}

fn another_game() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("again");
    let mut fixes = Quirks::FAITHFUL;
    fixes.set_reproduced(Quirk::HarvestIgnoresLabourCap, false);
    let (mut seats, port) = kit::game_fixing(&assets, 3, fixes);
    let mut outsider = kit::raw(port);
    kit::run(&mut seats, &assets, 40);
    let installs = seats[0].game.net.installs.clone();
    let start = |s: &Seat| s.game.net.origin.as_ref().expect("played from Start").start.clone();
    let hosts = |s: &l2_net::Start| (s.roster.fixes, s.roster.far_battles);
    let first = start(&seats[0]);
    let chosen = seats[0].game.chosen_gold;
    assert_ne!(chosen, 0);
    let seated = |r: &l2_net::Roster| r.players.iter().map(|p| (p.slot, p.name.clone(), p.shield)).collect::<Vec<_>>();
    end_for_everyone(&mut seats, &assets, &[1, 2]);
    kit::until(&mut seats, &assets, "all in the room", |s| s.iter().all(|x| x.live.is_none() && x.game.net.me.is_some()));
    for s in &seats {
        let r = &s.game.net.roster;
        assert_eq!(seated(r), seated(&first.roster), "each keeps seat, name and shield");
        assert_eq!(r.players.iter().filter(|p| p.ready).count(), 1, "only the host is ready");
        assert!(!s.game.net.lockstep && s.game.net.halted.is_none() && s.game.net.phase == Phase::Lobby);
    }

    kit::start(&mut seats, &assets, 3);
    let second = start(&seats[0]);
    assert_eq!((&second.setup, &second.save), (&first.setup, &first.save), "the same map and options");
    assert_ne!(second.seed, first.seed);
    assert_eq!(hosts(&second), hosts(&first), "and the host's fixes and zoom");
    assert_eq!(second.unseated_gold, chosen, "`carry_chosen_gold`'s, from the first game");
    assert_eq!(seats[0].game.net.installs, installs);
    kit::until(&mut seats, &assets, "the second game runs", |s| s.iter().all(|x| x.tick() > 300));
    let t = kit::common_tick(&seats);
    assert!(seats[0].hash_at(t).is_some());
    assert!(seats.iter().all(|s| s.hash_at(t) == seats[0].hash_at(t)), "the seats disagree at {t:?}");
    assert_eq!(seats.iter().map(|s| s.live().session.divergences()).sum::<u32>(), 0);
    while let Some((_, bytes)) = outsider.poll() {
        assert!(!matches!(decode_all(&bytes), Ok(Message::Tick(_))), "an outsider hears no game");
    }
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
    kit::until(&mut seats, &assets, "John is back", |s| s[1].game.net.me.is_some() && s[0].names() == ["Richard", "John"]);
    seats.push(Seat::joiner("Eleanor", 7, port));
    kit::until(&mut seats, &assets, "Eleanor is in", |s| s.iter().all(|x| x.game.net.me.is_some() && x.game.net.roster.len() == 3));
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
    kit::until(&mut seats[1..], &assets, "told", |s| matches!(&s[0].game.net.phase, Phase::Failed(w) if w == "The host has left the game."));
}

/// As above, but one pass of a stalled joiner reads the host's `Halt` and its disconnect together.
/// Ablation: `transport.peers().is_empty()` in `Driver::pump` (the joiner waits for ever);
/// `back_to = None` in `link::lobby` (the next room is headed with the lost host's name).
#[test]
fn a_joiner_that_stalled_while_the_host_left_is_told_too() {
    kit::big_stack(stalled);
}

fn stalled() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("again-stalled");
    let (mut seats, _) = kit::game(&assets, 2);
    seats[0].game.leaving = Some(Leaving::ToRoom);
    kit::until(&mut seats[..1], &assets, "the host is in the room", |s| s[0].driver.is_some());
    kit::run(&mut seats[..1], &assets, 20);
    seats[0].driver = None;
    std::thread::sleep(std::time::Duration::from_millis(50));
    kit::until(&mut seats[1..], &assets, "the box", |s| s[0].game.net.room);
    seats[1].game.leaving = Some(Leaving::ToRoom);
    kit::until(&mut seats[1..], &assets, "told", |s| matches!(&s[0].game.net.phase, Phase::Failed(w) if w == "The host has left the game."));

    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = silent.local_addr().unwrap().to_string();
    seats[1].game.net.requests.push(l2_game::net::Request::Join { address });
    kit::until(&mut seats[1..], &assets, "in another room", |s| s[0].game.net.phase == Phase::Lobby);
    assert_eq!(seats[1].game.net.back_to, None);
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
    kit::until(&mut seats, &assets, "both seated", |s| s[0].game.net.roster.len() == 2);
    let roster = seats[0].game.net.roster.clone();
    for (p, r) in roster.players.iter().zip(&roster.saved) {
        seats[0].game.net.requests.push(l2_game::net::Request::Assign { slot: p.slot, realm: r.realm });
    }
    kit::start(&mut seats, &assets, 2);
    kit::run(&mut seats, &assets, 40);
    end_for_everyone(&mut seats, &assets, &[1]);
    kit::until(&mut seats, &assets, "both back", |s| s.iter().all(|x| x.game.net.me.is_some()));
    assert!(seats.iter().all(|s| s.game.net.roster.saved.is_empty()), "the save is not offered again");
    kit::start(&mut seats, &assets, 2);
    assert!(seats.iter().all(|s| s.game.map_slot == saved.map_slot));
}
