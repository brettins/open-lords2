//! #359, C402: the host falls and the others play on, over TCP on 127.0.0.1.

use crate::game_over::{frame, to_the_room, ROOM};
use crate::kit::{self, Seat};
use crate::seats::assets;
use l2_game::game::Assets;
use l2_game::input::{Event, Key};
use l2_game::saves;
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::screens::net_wait::{Answer, NetWaitScreen};
use l2_kingdom::victory::Outcome;

/// The same edit on every world at one tick: the host's counties to realm 2, its units gone.
fn the_host_falls(seats: &mut [Seat], assets: &Assets) {
    kit::meet(seats, assets);
    for s in seats.iter_mut() {
        let k = &mut s.game.kingdom;
        for id in k.county_ids().collect::<Vec<_>>() {
            if k.counties[id].owner == 1 {
                k.counties[id].owner = 2;
            }
        }
        l2_kingdom::conquest::recount_realm_counties(&k.counties, &mut k.realms);
        for (_, u) in k.campaign.units.iter_mut().filter(|(_, u)| u.owner == 1) {
            u.owner = 2;
        }
    }
}

fn frames(seats: &mut [Seat], screens: &mut [Machine], assets: &Assets, n: u32) {
    for _ in 0..n {
        for (s, m) in seats.iter_mut().zip(screens.iter_mut()) {
            frame(s, m, assets);
        }
    }
}

fn frames_until(seats: &mut [Seat], screens: &mut [Machine], assets: &Assets, what: &str, done: impl Fn(&[Seat]) -> bool) {
    for _ in 0..6_000 {
        if done(seats) {
            return;
        }
        frames(seats, screens, assets, 1);
        std::thread::sleep(std::time::Duration::from_micros(200));
    }
    panic!("never: {what}; ticks {:?}", seats.iter().map(Seat::tick).collect::<Vec<_>>());
}

/// Three seats with the host out of the game and in the room.
fn fallen_host(assets: &Assets) -> (Vec<Seat>, Vec<Machine>) {
    let (mut seats, _) = kit::game(assets, 3);
    the_host_falls(&mut seats, assets);
    // The rules the player keeps for other games are not this world's.
    seats[0].game.net.own_fixes = Some(l2_kingdom::Quirks::FIXED);
    let mut screens: Vec<_> = (0..3).map(|_| Machine::new(ScreenId::Campaign)).collect();
    to_the_room(&mut seats, &mut screens, assets, 0);
    assert_eq!(seats[0].game.outcome(), Outcome::Lost);
    assert!(seats[0].live.is_none() && seats[0].game.net.others_play, "the host waits");
    (seats, screens)
}

/// Ablations: `world` always `None` in `end_session` (the joiners' game stops); the clone moved
/// after `restore_own`, or `!lockstep` in `leave::to_front_end` (the host's rules differ and the seats resync); `play_on` never ending
/// (nobody is back in the room); `save_season` in `play_on`.
#[test]
fn the_others_play_on_when_the_host_falls_and_all_meet_in_the_room() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("host-falls");
        let (mut seats, mut screens) = fallen_host(&assets);
        for e in saves::list() {
            saves::remove(&e.name).unwrap();
        }
        let (at, turn) = (seats[1].tick(), seats[1].game.turns_played);
        frames_until(&mut seats, &mut screens, &assets, "two more seasons", |s| {
            s[1..].iter().all(|x| x.game.turns_played >= turn + 2 && x.tick() > at + 500)
        });
        assert!(seats[1..].iter().all(|s| s.game.net.halted.is_none()), "the joiners' game stopped");
        assert_eq!(screens[0].ids(), ROOM);
        kit::agree(&seats[1..]);
        assert!(saves::list().iter().any(|e| e.name == saves::NET_AUTOSAVES[0]), "the host saves each season still");
        kit::shot(&mut screens[0], &Ctx { game: &mut seats[0].game, assets: &assets }, "host-waits");

        for i in [1, 2] {
            seats[i].game.leaving = Some(l2_game::screens::leave::Leaving::ToRoom);
        }
        frames_until(&mut seats, &mut screens, &assets, "all in the room", |s| {
            s.iter().all(|x| x.live.is_none() && x.game.net.me.is_some() && x.names().len() == 3)
        });
        assert!(!seats[0].game.net.others_play);
        kit::start(&mut seats, &assets, 3);
        kit::until(&mut seats, &assets, "another game", |s| s.iter().all(|x| x.tick() > 60));
    });
}

/// Ablations: the `ComputerPlays` arm of `Live::from_joiner`, or its send in `Live::control`
/// (the last player waits for ever); `Answer::ComputerPlays` for a joiner in `NetWaitScreen::answers`.
#[test]
fn a_joiner_stops_waiting_for_a_dropped_player_when_the_host_is_out() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("host-falls-drop");
        let (mut seats, mut screens) = fallen_host(&assets);
        let john = seats[2].game.player as usize;
        drop(seats.pop());
        frames_until(&mut seats, &mut screens, &assets, "John is awaited", |s| s[1].game.net.waiting == ["John"]);
        frames(&mut seats, &mut screens, &assets, 2);
        assert_eq!(screens[1].top_id(), Some(ScreenId::NetWait));
        assert_eq!(screens[0].ids(), ROOM, "no box over the room");
        let mut ctx = Ctx { game: &mut seats[1].game, assets: &assets };
        assert_eq!(NetWaitScreen::answers(&ctx)[0], Answer::ComputerPlays);
        kit::shot(&mut screens[1], &ctx, "joiner-chooses");
        screens[1].handle(Event::KeyDown(Key::Enter), &mut ctx);
        let at = seats[1].tick();
        frames_until(&mut seats, &mut screens, &assets, "the game goes on", |s| s[1].tick() > at + 200);
        assert!(!seats[1].game.kingdom.realms[john].is_human, "the computer plays John's realm");
        assert!(seats[1].game.net.waiting.is_empty());
    });
}

/// Ablations: `leave_behind` in `link::lobby` (the joiners read of a lost connection), or its
/// `others_play = false` (Escape stays dead on the lobby page); the
/// `others_play` guard in `LobbyScreen::handle` (a key stops the others' game).
#[test]
fn only_the_leave_button_takes_the_fallen_host_away_and_the_others_are_told() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("host-falls-leaves");
        let (mut seats, mut screens) = fallen_host(&assets);
        for e in [Event::KeyDown(Key::Escape), Event::KeyDown(Key::Enter), Event::RightClick { x: 320, y: 240 }] {
            screens[0].handle(e, &mut Ctx { game: &mut seats[0].game, assets: &assets });
        }
        frames(&mut seats, &mut screens, &assets, 20);
        assert_eq!(screens[0].ids(), ROOM);
        assert!(seats[1].game.net.halted.is_none());
        screens[0].handle(Event::Click { x: 416, y: 326 }, &mut Ctx { game: &mut seats[0].game, assets: &assets });
        frames_until(&mut seats, &mut screens, &assets, "told", |s| s[1..].iter().all(|x| x.game.net.halted.is_some()));
        assert_eq!(seats[1].game.net.halted.as_deref(), Some("Richard left the game."));
        assert!(!seats[1].game.net.room, "no room to go back to");
        let mut page = Machine::new(ROOM[0]);
        page.push(ScreenId::Lobby);
        page.handle(Event::KeyDown(Key::Escape), &mut Ctx { game: &mut seats[0].game, assets: &assets });
        assert_eq!(page.ids(), ROOM[..1], "Escape works again once the host has left");
    });
}

/// While the host itself is silent no answer reaches it. Ablation: `host_silent` in `NetWaitScreen::answers`.
#[test]
fn a_joiner_can_only_leave_a_silent_host() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let mut game = l2_game::Game::new(1);
    game.net.quiet = vec!["Richard".into()];
    assert_eq!(NetWaitScreen::answers(&Ctx { game: &mut game, assets: &assets }).len(), 2);
    game.net.host_silent = true;
    assert_eq!(NetWaitScreen::answers(&Ctx { game: &mut game, assets: &assets }).len(), 1);
}

/// *End game for all*, chosen while the "Defeat!" letter is up, ends it for all.
/// Ablation: `leaving == Leaving::Over` in `end_session`.
#[test]
fn a_defeated_host_can_still_end_the_game_for_everyone() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("host-falls-ends");
        let (mut seats, _) = kit::game(&assets, 2);
        seats[0].game.campaign.outcome = Outcome::Lost;
        seats[0].game.leaving = Some(l2_game::screens::leave::Leaving::ToRoom);
        kit::until(&mut seats, &assets, "told", |s| s[1].game.net.room);
        assert!(!seats[0].game.net.others_play);
    });
}
