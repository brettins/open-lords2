//! #233: a network game played to its end over TCP on 127.0.0.1. The joiner's realm is
//! wiped out, then the host wins; each seat's screens are driven as a player drives them.

use crate::kit::{self, Seat};
use crate::seats::assets;
use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::net::{Phase, QUIET, TIMEOUT};
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::screens::setup::SetupPage;
use l2_kingdom::ai_army::Mission;
use l2_kingdom::unit::UnitKind;
use l2_kingdom::victory::Outcome;

const ROOM: [ScreenId; 2] = [ScreenId::Setup(SetupPage::Title), ScreenId::Lobby];
const MAX_PASSES: u32 = 6_000;

/// The same edit on both worlds at one tick: every county to realm 1.
fn hand_every_county_to_the_host(seats: &mut [Seat], assets: &Assets) {
    for _ in 0..2_000 {
        if seats[0].tick() == seats[1].tick() {
            break;
        }
        let behind = if seats[0].tick() < seats[1].tick() { 0 } else { 1 };
        seats[behind].pump(assets);
    }
    assert_eq!(seats[0].tick(), seats[1].tick(), "the seats never met on a tick");
    for s in seats.iter_mut() {
        let k = &mut s.game.kingdom;
        for id in k.county_ids().collect::<Vec<_>>() {
            k.counties[id].owner = 1;
        }
        l2_kingdom::conquest::recount_realm_counties(&k.counties, &mut k.realms);
    }
}

/// #463: an army on JOIN_GARRISON (`0x004A6270`) with no castle left disbands, and its lord falls
/// (`L2.eng` 194). Off that mission the lord stays in play and the host has not won yet.
fn keep_the_last_lord_in_play(seats: &mut [Seat]) {
    for s in seats.iter_mut() {
        let units = s.game.kingdom.campaign.units.iter_mut();
        for (_, u) in units.filter(|(_, u)| u.mission == Mission::JOIN_GARRISON) {
            u.mission = Mission::SEEK_ENEMY;
        }
    }
}

/// One frame of a seat as `App::about_to_wait` runs it; a letter or the end screen that
/// has been up a frame is clicked away.
fn frame(seat: &mut Seat, m: &mut Machine, assets: &Assets) {
    let was = m.top_id();
    if seat.live.is_some() && !m.ids().contains(&ScreenId::Lobby) {
        seat.play();
    }
    match seat.live.as_mut() {
        Some(live) => live.pump(&mut seat.game),
        None => seat.pump(assets),
    }
    let mut ctx = Ctx { game: &mut seat.game, assets };
    m.update(&mut ctx);
    match m.top_id().filter(|&id| Some(id) == was) {
        Some(ScreenId::Message) => m.handle(Event::RightClick { x: 320, y: 240 }, &mut ctx),
        Some(ScreenId::Conquest) => m.handle(Event::Release { x: 320, y: 240 }, &mut ctx),
        _ => {}
    }
    l2_game::net::end_session(&mut seat.live, &mut seat.driver, &mut seat.game);
}

/// Frames until `seat`'s screens reach the room.
fn to_the_room(seats: &mut [Seat], screens: &mut [Machine], assets: &Assets, seat: usize) {
    for _ in 0..MAX_PASSES {
        if screens[seat].ids() == ROOM {
            return;
        }
        for (s, m) in seats.iter_mut().zip(screens.iter_mut()) {
            frame(s, m, assets);
        }
    }
    let s = &seats[seat];
    panic!("seat {seat} never left: {:?}, {:?}, halted {:?}", screens[seat].ids(), s.game.outcome(), s.game.net.halted);
}

/// #233, C342: the seat waits in the room, past every timeout, with no network box over it.
fn waits_in_the_room(seats: &mut [Seat], screens: &mut [Machine], assets: &Assets) {
    for _ in 0..QUIET + TIMEOUT + 100 {
        for (s, m) in seats.iter_mut().zip(screens.iter_mut()) {
            frame(s, m, assets);
        }
        assert_eq!(screens[1].ids(), ROOM);
    }
    let net = &seats[1].game.net;
    assert!(seats[1].live.is_none() && !net.lockstep && net.waiting.is_empty() && net.halted.is_none());
    assert_eq!(net.back_to.as_deref(), Some("Richard"), "still waiting: the host plays on");
    assert_eq!(net.phase, Phase::Lobby);
    kit::shot(&mut screens[1], &Ctx { game: &mut seats[1].game, assets }, "waits");
}

/// #360, C342. The loser waits for the host's game to end, then both are in the room.
/// Ablations: `leave::to_room` in `conquest::leave_ending` (each goes to the title page);
/// the `Finished` arm in `Live::from_joiner` (the host waits for a dropped player);
/// `chain(&self.resting)` in `Live::into_room` (the loser is never seated).
#[test]
fn a_seat_whose_game_is_over_waits_for_the_others_in_the_room() {
    kit::big_stack(played_out);
}

fn played_out() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("over");
    let (mut seats, _) = kit::game(&assets, 2);
    hand_every_county_to_the_host(&mut seats, &assets);
    keep_the_last_lord_in_play(&mut seats);
    let mut screens = [Machine::new(ScreenId::Campaign), Machine::new(ScreenId::Campaign)];

    to_the_room(&mut seats, &mut screens, &assets, 1);
    assert_eq!(seats[1].game.outcome(), Outcome::Lost);
    assert_eq!(seats[0].game.outcome(), Outcome::InPlay, "the computer's lord still has an army");
    let at = seats[0].tick();
    waits_in_the_room(&mut seats, &mut screens, &assets);
    kit::until(&mut seats[..1], &assets, "the host plays on", |s| s[0].tick() > at + 100);
    assert!(seats[0].game.net.halted.is_none() && seats[0].game.net.waiting.is_empty());

    // The host plays on alone, so its world is its own to edit: the last lord's armies change sides.
    for (_, u) in seats[0].game.kingdom.campaign.units.iter_mut() {
        if u.kind == UnitKind::Army {
            u.owner = 1;
        }
    }
    to_the_room(&mut seats, &mut screens, &assets, 0);
    assert_eq!(seats[0].game.outcome(), Outcome::Won);
    for _ in 0..2_000 {
        if seats[1].game.net.me.is_some() {
            break;
        }
        for (s, m) in seats.iter_mut().zip(screens.iter_mut()) {
            frame(s, m, &assets);
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    for s in &seats {
        assert_eq!(s.names(), ["Richard", "Matilda"], "one room holds both");
        assert!(s.live.is_none() && s.game.net.back_to.is_none());
    }
}

/// #496: another lord falls in the season that turns under the loser's film. Ablation:
/// `|| ends_the_game(id)` in `tick_gate::season_keeps` (the loser's outcome is `InPlay`).
#[test]
fn a_lord_who_falls_during_the_losers_film_does_not_undo_the_loss() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("over-496");
        let (mut seats, _) = kit::game(&assets, 2);
        hand_every_county_to_the_host(&mut seats, &assets);
        let mut screens = [Machine::new(ScreenId::Campaign), Machine::new(ScreenId::Campaign)];
        to_the_title(&mut seats, &mut screens, &assets, 1);
        assert_eq!(seats[1].game.outcome(), Outcome::Lost);
        assert!(!seats[1].game.kingdom.realms[3].in_play, "the other lord fell meanwhile");
    });
}

/// #233: the loser's leave reaches the winner mid-ending. Ablation: either `!over` in
/// `Machine::keep_halt_on_top` (the stopped box, or the waiting box, opens over the victory).
#[test]
fn a_stopped_game_does_not_break_into_the_ending_of_a_seat_that_won() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let mut game = l2_game::Game::new(1);
    game.net.lockstep = true;
    game.net.halted = Some("Richard ended the game.".into());
    game.kingdom.realms[game.player as usize + 1].in_play = true;
    let mut m = Machine::new(ScreenId::Campaign);
    m.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(m.top_id(), Some(ScreenId::NetHalt), "a game still in play is told");
    game.campaign.outcome = Outcome::Won;
    game.net.quiet = vec!["Richard".into()];
    m.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(m.ids(), vec![ScreenId::Campaign], "a network box over the ending");
    game.net.halted = None;
    m.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(m.ids(), vec![ScreenId::Campaign], "the waiting box over the ending");
}

/// #241: the box stays off a seat whose last opponent has fallen, before its victory letter
/// shows. Ablation: the `opponents_in_play` arm of `Machine::keep_halt_on_top`.
#[test]
fn a_stopped_game_waits_for_the_winner_to_read_the_fall() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let mut game = l2_game::Game::new(1);
    game.net.lockstep = true;
    game.net.halted = Some("Richard was defeated.".into());
    let foe = game.player as usize + 1;
    game.kingdom.realms[foe].in_play = true;
    let mut m = Machine::new(ScreenId::Campaign);
    m.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(m.top_id(), Some(ScreenId::NetHalt), "one opponent still stands");
    game.kingdom.realms[foe].in_play = false;
    m.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(m.ids(), vec![ScreenId::Campaign], "the box opened over the fall");
}
