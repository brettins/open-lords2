//! C403: a game goes on when its host leaves or is lost. Seats over TCP on 127.0.0.1 (`kit`).

use crate::kit::{self, Seat};
use crate::seats::assets;
use l2_game::game::Assets;
use l2_game::screens::leave::Leaving;
use l2_game::turn::Question;
use l2_kingdom::victory::Outcome;
use l2_net::PlayerSlot;

const QUESTION: Question = Question {
    attacker: 1,
    defender: 2,
    county: 1,
    is_siege: false,
    attacker_owner: 2,
    defender_owner: 1,
    attacker_men: 1,
    defender_men: 1,
    attacker_roster: [0; 7],
    defender_roster: [0; 7],
    choice_owner: 2,
    castle_level: None,
};

pub fn hosts(s: &Seat) -> bool {
    s.live.is_some() && s.game.net.hosting
}

/// Players get their slots as they connect, so which seat is next varies from run to run.
pub fn host_at(seats: &[Seat]) -> usize {
    seats.iter().position(hosts).expect("a host")
}

/// Every seat plays the same game under one host, nobody awaited, and it moves on.
pub fn play_on_together(seats: &mut [Seat], assets: &Assets) {
    kit::until(seats, assets, "all back", |s| {
        s.iter().filter(|s| hosts(s)).count() == 1 && s.iter().all(|s| s.game.net.waiting.is_empty() && !s.game.net.host_silent)
    });
    let from = seats.iter().map(Seat::tick).max().unwrap();
    kit::until(seats, assets, "ticks", |s| s.iter().all(|s| s.tick() > from + 150));
    kit::meet(seats, assets);
    kit::agree(seats);
    assert!(seats.iter().all(|s| s.game.net.halted.is_none() && s.game.net.refused == 0));
}

pub fn with_seats(tag: &'static str, n: u8, go: impl FnOnce(Vec<Seat>, &Assets) + Send + 'static) {
    kit::big_stack(move || {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope(tag);
        let (mut seats, _) = kit::game(&assets, n);
        kit::run(&mut seats, &assets, 20);
        go(seats, &assets);
    });
}

/// Ablations: `take_over` on a goodbye in `lose_host` (the others wait for a host that left); the
/// `Ways` in `name_heir` (they stop); `net.host` in `take_over` (the leaver's realm stays unplayed);
/// `goodbye` in `move_to` (nobody reads who left); `may_give` in `welcome`; `asked` in `move_to`;
/// `inbox.retain` in `Session::take_over` (the host changes at another step);
/// either half of `is_moving` (a box names them); `moving` in `awaits`.
#[test]
fn the_host_leaves_and_the_others_play_on() {
    with_seats("takeover-leaves", 4, |mut seats, assets| {
        let realm = seats[0].game.player as usize;
        seats[0].game.leaving = Some(Leaving::Leave);
        seats[0].pump(assets);
        assert!(seats[0].live.is_none());
        let mut rest = seats.split_off(1);
        rest.iter_mut().for_each(|s| s.game.net.asked = Some((QUESTION, 0, true)));
        kit::until(&mut rest, assets, "the game stands", |s| s.iter().any(|s| hosts(s) && s.game.net.awaits()));
        let stood = rest[host_at(&rest)].tick();
        let changed = std::cell::RefCell::new(std::collections::BTreeMap::new());
        let watch = |s: &[Seat]| {
            for (i, s) in s.iter().enumerate().filter(|(_, s)| s.live().session.authority() == PlayerSlot::new(1)) {
                changed.borrow_mut().entry(i).or_insert(s.tick());
            }
        };
        let said = "The Knight now plays Richard's realm.";
        for i in 0..3 {
            kit::until(&mut rest, assets, "told who left", |s| {
                watch(s);
                assert!(s.iter().all(|s| !s.game.net.names_missing()), "a box names a player who left");
                s[i].game.net.notice.as_ref().is_some_and(|n| n.0 == said)
            });
        }
        assert_eq!(changed.into_inner().into_values().collect::<Vec<_>>(), [stood; 3], "the host changed at another step");
        kit::until(&mut rest, assets, "all back", |s| {
            assert!(s.iter().all(|s| s.game.net.notice.as_ref().is_none_or(|n| !n.0.contains("is back"))));
            assert!(s.iter().all(|s| !s.game.net.names_missing()), "a box names players who never left");
            s.iter().all(|s| s.game.net.waiting.is_empty() && !s.game.net.host_silent)
        });
        assert!(rest.iter().filter(|s| !hosts(s)).all(|s| s.game.net.asked.is_none()), "an answer the old host never passed on locks the box");
        play_on_together(&mut rest, assets);
        assert_eq!(rest[host_at(&rest)].game.net.me, Some(PlayerSlot::new(1)), "the next in line");
        assert!(rest.iter().all(|s| !s.game.kingdom.realms[realm].is_human), "the computer has the leaver's realm");
        assert!(rest.iter().all(|s| s.game.seats.len() == 3));
    });
}

/// Two answers would let one click hand the realms of players on their way back to the computer.
/// Ablations: `self.settles()` in `Live::pump`; `is_moving` true for the old host.
#[test]
fn a_new_host_cannot_give_away_players_still_on_their_way() {
    with_seats("takeover-settles", 3, |mut seats, assets| {
        let next = seats.iter().position(|s| s.game.net.me == Some(PlayerSlot::new(1))).unwrap();
        let mut heir = vec![seats.remove(next)];
        seats.remove(0);
        kit::until(&mut heir, assets, "a new host", |s| hosts(&s[0]));
        assert_eq!(heir[0].game.net.waiting, ["Richard"], "who never left is not missed yet");
        assert!(heir[0].game.net.awaits());
        kit::until(&mut heir, assets, "both missed", |s| s[0].game.net.waiting.len() == 2);
        assert!(heir[0].game.net.host_silent, "both may be given away");
        kit::until(&mut heir, assets, "it waited long enough", |s| !s[0].game.net.host_silent);
    });
}

/// The old host is awaited like anyone, and any seat may stop waiting. Twice, so the second new
/// host was a player taken back. Ablations: `retell` in `admit` (the second host loss stops the game);
/// `Session::take_over` (the seats keep the dead host's authority); `old == r.authority` in `move_to`.
#[test]
fn hosts_are_lost_one_after_another() {
    with_seats("takeover-lost", 4, |mut seats, assets| {
        for left in [3, 2] {
            let host = host_at(&seats);
            drop(seats.remove(host));
            kit::until(&mut seats, assets, "the lost host awaited alone", |s| {
                assert!(s.iter().all(|s| s.game.net.notice.as_ref().is_none_or(|n| n.0 != "Connected again.")), "a new host is announced");
                s.iter().all(|s| s.game.net.waiting.len() == 1 && !s.game.net.host_silent)
            });
            assert_eq!(seats.iter().filter(|s| hosts(s)).count(), 1);
            seats[left - 1].game.net.computer_plays = true;
            play_on_together(&mut seats, assets);
            assert_eq!(seats[0].game.seats.len(), left);
        }
    });
}

/// A host cut off from everyone, still running, finds them again and plays on as one of them.
/// Ablations: `look_for_the_others` (it waits for players who are elsewhere); `TcpTransport::empty` in
/// `lose_host` (it never learns that they are gone).
#[test]
fn a_host_that_was_only_silent_comes_back_as_a_player() {
    with_seats("takeover-back", 3, |mut seats, assets| {
        let old = seats.remove(0);
        kit::until(&mut seats, assets, "a new host", |s| s.iter().any(hosts));
        kit::until(&mut seats, assets, "the other back", |s| s.iter().all(|s| s.game.net.waiting == ["Richard"] && !s.game.net.host_silent));
        seats.push(old);
        play_on_together(&mut seats, assets);
        assert!(!hosts(&seats[2]), "the old host does not host again");
        assert_eq!(seats[0].game.seats.len(), 3, "and still has its realm");
    });
}

/// Only its own connection broke: the next in line goes back, and does not split the game.
/// Ablation: `ROUNDS`' `rounds >= ROUNDS` as `true`.
#[test]
fn the_next_in_line_goes_back_to_a_host_that_still_plays() {
    with_seats("takeover-blip", 3, |mut seats, assets| {
        let next = seats.iter().position(|s| s.game.net.me == Some(PlayerSlot::new(1))).unwrap();
        seats[next].live.as_mut().unwrap().cut();
        kit::until(&mut seats, assets, "missed", |s| !s[0].game.net.waiting.is_empty());
        kit::until(&mut seats, assets, "back", |s| {
            assert!(!hosts(&s[next]), "it took over from a host that plays");
            s[0].game.net.waiting.is_empty()
        });
        play_on_together(&mut seats, assets);
        assert!(hosts(&seats[0]));
    });
}

/// The next in line is cut off long enough to take over alone, then finds the game it left.
/// Ablation: `takeover.ways = old_at` in `take_over` (two hosts, each waiting for the other).
#[test]
fn a_player_who_took_over_alone_goes_back_to_the_game() {
    with_seats("takeover-split", 3, |mut seats, assets| {
        let next = seats.iter().position(|s| s.game.net.me == Some(PlayerSlot::new(1))).unwrap();
        seats[next].live.as_mut().unwrap().cut();
        kit::until_only(&mut seats[next], assets, hosts);
        play_on_together(&mut seats, assets);
        assert!(hosts(&seats[0]));
        assert_eq!(seats[0].game.seats.len(), 3);
    });
}

pub fn service() -> String {
    let relay = l2_relay::Relay::bind("127.0.0.1:0").expect("a loopback port");
    let at = relay.local_addr().unwrap().to_string();
    relay.with_config(l2_relay::Config { log: false, ..Default::default() }).spawn();
    at
}

/// By code: the next in line takes the code over and the others come back by it,
/// twice; whoever came back first is next in line only until a lower slot is back. Ablations: the
/// `Heir` to `old` in `name_heir` (two take over, one run in three); `Host::take` in `take_over`; the service's `TAKE`.
#[test]
fn a_game_joined_by_code_keeps_its_code() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("takeover-code");
        let (mut seats, code) = kit::game_by_code(&assets, 4, &service());
        for left in [3, 2] {
            let host = host_at(&seats);
            drop(seats.remove(host));
            kit::until(&mut seats, &assets, "the lost host awaited alone", |s| {
                s.iter().all(|s| s.game.net.waiting.len() == 1 && !s.game.net.host_silent)
            });
            seats[left - 1].game.net.computer_plays = true;
            play_on_together(&mut seats, &assets);
            let host = seats[host_at(&seats)].live();
            assert_eq!(host.code(), Some(code.as_str()));
        }
    });
}

/// Everyone joined by address, so the service forgets the code with its host.
/// Ablation: `open.chain` in `name_heir` as the code alone (the others find nobody).
#[test]
fn a_code_nobody_joined_by_leaves_the_address() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("takeover-both");
        let (mut seats, _) = kit::coded(&assets, 3, &service(), false);
        seats.remove(0);
        kit::until(&mut seats, &assets, "a new host", |s| s.iter().any(hosts));
        kit::until(&mut seats, &assets, "both told", |s| s.iter().all(|s| s.game.net.waiting == ["Richard"] && !s.game.net.host_silent));
        seats[1].game.net.computer_plays = true;
        play_on_together(&mut seats, &assets);
    });
}

/// The game ends for good under the new host: everyone still there is in its room, and the room's
/// host has slot 0. Ablation: `place` in `Driver::reopen` (two players share a slot, one is dropped).
#[test]
fn the_new_hosts_game_ends_in_its_room() {
    with_seats("takeover-room", 3, |mut seats, assets| {
        let old = seats.remove(0);
        kit::until(&mut seats, assets, "a new host", |s| s.iter().any(hosts));
        seats.push(old);
        play_on_together(&mut seats, assets);
        let host = host_at(&seats);
        let mut slots: Vec<_> = seats.iter().map(|s| s.game.net.me.unwrap()).collect();
        seats[host].game.campaign.outcome = Outcome::Won;
        seats[host].game.leaving = Some(Leaving::Over);
        kit::until(&mut seats, assets, "stopped", |s| s.iter().filter(|s| s.game.net.room).count() == 2);
        for s in seats.iter_mut().filter(|s| s.game.net.room) {
            s.game.leaving = Some(Leaving::ToRoom);
        }
        kit::until(&mut seats, assets, "all in the room", |s| s.iter().all(|s| s.live.is_none() && s.names().len() == 3));
        slots.swap(host, 2);
        assert_eq!(seats.iter().map(|s| s.game.net.me.unwrap()).collect::<Vec<_>>(), slots, "the two hosts changed places");
        assert_eq!(seats[host].game.net.me, Some(PlayerSlot::new(0)));
    });
}
