//! #155: W, A, S and D held pan the campaign map, `ours/map-wasd-pan`.

use super::super::*;
use crate::screens::saveload::Mode;

fn seat() -> (crate::Game, crate::game::Assets, crate::screen::Machine) {
    let mut game = crate::Game::new(1);
    game.prefs.tip_screens = false;
    (game, crate::game::Assets::placeholder(), crate::screen::Machine::new(ScreenId::Campaign))
}

fn hold(m: &mut crate::screen::Machine, keys: &str) {
    for c in keys.chars() {
        assert!(m.hold_pan_key(c, true), "{c} is a pan key");
    }
}

/// Ablation, run: `held` as `PanKeys::default()` in `Machine::scroll_dir` and every row fails.
#[test]
fn held_keys_name_the_edge_ladders_direction() {
    let (game, assets, _) = seat();
    for (keys, want) in [
        ("W", Some(Dir::N)),
        ("A", Some(Dir::W)),
        ("S", Some(Dir::S)),
        ("D", Some(Dir::E)),
        ("WD", Some(Dir::NE)),
        ("SA", Some(Dir::SW)),
        ("WS", None),
        ("WSD", Some(Dir::E)),
    ] {
        let mut m = crate::screen::Machine::new(ScreenId::Campaign);
        hold(&mut m, keys);
        assert_eq!(m.scroll_dir(&game, assets.frame_w), want, "{keys} held");
    }
}

/// Ablation, run: drop `*key = down` from `PanKeys::hold` and the release row fails.
#[test]
fn a_release_or_lost_focus_stops_the_pan() {
    let (game, assets, mut m) = seat();
    hold(&mut m, "WD");
    m.hold_pan_key('W', false);
    assert_eq!(m.scroll_dir(&game, assets.frame_w), Some(Dir::E), "W released");
    m.release_pan_keys();
    assert_eq!(m.scroll_dir(&game, assets.frame_w), None, "focus lost");
    assert!(!m.hold_pan_key('Q', true), "Q is not a pan key");
}

/// #192. Ablation, run: drop `self.handle(Event::PointerLeft, ctx)` from `Machine::focus_lost`
/// and the edge row fails.
#[test]
fn lost_focus_stops_a_pointer_resting_on_the_edge() {
    let (mut game, assets, mut m) = seat();
    hold(&mut m, "S");
    m.handle(Event::Pointer { x: 0, y: 240 }, &mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(m.scroll_dir(&game, assets.frame_w), Some(Dir::W), "the pointer on the west edge");
    m.focus_lost(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(m.scroll_dir(&game, assets.frame_w), None, "another window is in front");
    m.handle(Event::Pointer { x: 0, y: 240 }, &mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(m.scroll_dir(&game, assets.frame_w), Some(Dir::W), "the pointer moved in the game again");
}

/// The text-field guard. Ablation, run: drop `!map_on_top ||` from `edge_scroll::keys` and the
/// save box row fails.
#[test]
fn nothing_pans_while_a_text_field_or_a_box_is_over_the_map() {
    let (mut game, assets, mut m) = seat();
    hold(&mut m, "W");
    assert_eq!(m.scroll_dir(&game, assets.frame_w), Some(Dir::N));
    m.push(ScreenId::SaveLoad(Mode::Save));
    m.handle(Event::Text('w'), &mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(m.scroll_dir(&game, assets.frame_w), None, "the save box has the keyboard");
    m.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(game.scroll_dir, None, "the frame's g_mapScrollDir");
}

/// Ablation, run: read `self.pan_keys` without `game.prefs.wasd_pan` and the switch row fails.
#[test]
fn the_switch_and_the_edges_refusals_hold_the_keys_too() {
    let (mut game, assets, mut m) = seat();
    hold(&mut m, "D");
    game.prefs.wasd_pan = false;
    assert_eq!(m.scroll_dir(&game, assets.frame_w), None, "Options: WASD scrolls map Off");
    game.prefs.wasd_pan = true;
    game.map_zoom_far = true;
    assert_eq!(m.scroll_dir(&game, assets.frame_w), None, "g_mapZoom == 2");
}

/// The pan is `Machine` state; a network seat's keys reach neither the outbox nor the digest.
/// Ablation, run: `out.bool(game.scroll_dir.is_some())` in `encode_net` and the digests differ.
#[test]
fn a_network_seats_pan_stays_out_of_the_command_stream_and_the_digest() {
    use l2_net::Simulation;
    let digest = |g: &crate::Game| {
        let mut c = l2_net::Canonical::hashing();
        crate::net::NetGame::new(g.clone()).encode_state(&mut c);
        c.finish()
    };
    let (mut still, assets, mut idle) = seat();
    still.net.lockstep = true;
    let mut panned = still.clone();
    let (_, _, mut m) = seat();
    hold(&mut m, "WD");
    for _ in 0..30 {
        idle.update(&mut Ctx { game: &mut still, assets: &assets });
        m.update(&mut Ctx { game: &mut panned, assets: &assets });
    }
    assert_eq!(panned.scroll_dir, Some(Dir::NE), "the seat is panning");
    assert!(panned.net.outbox.is_empty(), "{:?}", panned.net.outbox);
    assert_eq!(digest(&panned), digest(&still));
}
