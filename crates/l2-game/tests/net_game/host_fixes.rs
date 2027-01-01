//! #300: a joiner plays the host's rule fixes, is never refused for its own, and
//! has its own back afterwards. `docs/netcode.md` D-12.

use crate::kit::{self, Seat};
use l2_game::net::{self, Phase};
use l2_game::screens::lobby::settings_lines;
use l2_kingdom::{Quirk, Quirks};

fn fixing(bugs: &[Quirk]) -> Quirks {
    let mut q = Quirks::FAITHFUL;
    for b in bugs {
        q.set_reproduced(*b, false);
    }
    q
}

/// Ablations: `with_fixes` in `host_lobby` (the room's line counts none of the host's);
/// `fixes(&start.roster)` in `net::new_game` given the joiner's own set (the worlds'
/// sets and hashes part); `own_fixes` in `link::started`, or `quirks_follow_prefs` in
/// `continue_alone` (the game goes on with the host's set); `restore_own` in `end_session`;
/// `with_far_battles` in `link::lobby`, or `Game::battle_zoomed_out`'s lockstep arm.
#[test]
fn two_players_with_different_fixes_join_and_play_the_same_game() {
    let Some(assets) = crate::seats::assets() else { l2_testkit::skip!("no install") };
    let _dir = kit::scope("host-fixes");
    let hosts = fixing(&[Quirk::HarvestIgnoresLabourCap, Quirk::EventDeckParityLocksOutEvenCounties]);
    let joiners = fixing(&[Quirk::AiUnrestDeadBand]);
    let (host, port) = kit::host_fixing(&assets, None, hosts);
    let mut joiner = Seat::joiner("Matilda", 1, port);
    joiner.game.kingdom.options.quirks = joiners;
    joiner.game.prefs.fixes = joiners;
    let mut seats = vec![host, joiner];

    kit::until(&mut seats, &assets, "the joiner is in the room", |s| {
        assert!(!matches!(s[1].game.net.phase, Phase::Failed(_)), "{:?}", s[1].game.net.phase);
        s[1].game.net.phase == Phase::Lobby && s[1].game.net.me.is_some()
    });
    let playing = hosts.online();
    let fixed = playing.tally().1 - playing.tally().0;
    assert_eq!(seats[1].game.net.roster.fixes, playing.bits());
    let lines = ["Richard's settings:".to_string(), format!("{fixed} original bugs fixed, battlefield zoomed out")];
    assert_eq!(settings_lines(&seats[1].game.net), Some(lines));
    assert_eq!(settings_lines(&seats[0].game.net), None, "the host chose them");
    assert!(!seats[1].game.battle_zoomed_out(), "the lobby leaves the joiner's own zoom alone");
    assert_eq!(seats[1].game.kingdom.options.quirks, joiners, "the lobby leaves the joiner's world alone");

    kit::start(&mut seats, &assets, 2);
    for s in &seats {
        assert_eq!(s.game.kingdom.options.quirks, playing);
    }
    assert_eq!((seats[0].game.own_quirks(), seats[1].game.own_quirks()), (hosts, joiners));
    assert!(seats.iter().all(|s| s.game.battle_zoomed_out()), "every seat fights at the host's zoom");
    assert!(!seats[1].game.prefs.battle_zoomed_out, "the joiner's own choice is kept");

    kit::until(&mut seats, &assets, "sixty ticks", |s| s.iter().all(|x| x.tick() > 60));
    let t = kit::common_tick(&seats);
    assert!(seats[0].hash_at(t).is_some());
    assert_eq!(seats[0].hash_at(t), seats[1].hash_at(t), "the seats disagree at {t:?}");
    assert!(seats.iter().all(|s| !s.live().session.is_halted()));

    let game = &mut seats[1].game;
    net::continue_alone(game);
    assert_eq!(game.kingdom.options.quirks, joiners, "alone, the game plays by the joiner's own fixes (C464)");
    assert_eq!(game.own_quirks(), joiners, "and the joiner's next game is their own set");
    assert!(!game.battle_zoomed_out(), "and so is the zoom");

    let host = &mut seats[0];
    host.game.leaving = Some(l2_game::screens::leave::Leaving::Leave);
    assert!(net::end_session(&mut host.live, &mut host.driver, &mut host.game));
    assert_eq!(host.game.kingdom.options.quirks, hosts, "a host who leaves has its own set, less the online three");
}
