//! C422, #638: the county map zoomed out. Scales 2, 3 and 5 are 1920x1080, 2560x1440 and 3840x2400.

use super::super::*;
use crate::game::{Assets, Game};
use crate::input::Key;

const Z: Event = Event::KeyDown(Key::Char('Z'));
const WINDOWS: [(i32, u32); 5] = [(853, 2), (640, 2), (853, 3), (768, 5), (1706, 2)];

pub(super) fn world() -> Option<(Game, Assets)> {
    let dir = l2_testkit::install_dir()?;
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let assets = Assets::art(&platform.vfs).expect("assets load");
    let save = l2_testkit::fixture_save("battle-before.sav").ok()?;
    let game = crate::scenario::from_save(&save, l2_kingdom::tables::Tables::DEFAULT).expect("the fixture loads");
    Some((game, assets))
}

macro_rules! world {
    () => {
        match world() {
            Some(w) => w,
            None => l2_testkit::skip!("no game install or no battle-before.sav"),
        }
    };
}

pub(super) fn window(assets: &mut Assets, (fw, k): (i32, u32)) {
    (assets.frame_w, assets.window_scale) = (fw, k);
}

fn send(s: &mut MapScreen, e: Event, game: &mut Game, assets: &Assets) {
    s.handle(e, &mut Ctx { game, assets });
}

/// A map at `view`, its original window in the middle.
pub(super) fn at(view: (i32, i32), game: &mut Game, assets: &Assets) -> MapScreen {
    let mut s = MapScreen::new();
    game.loaded_view = Some(view);
    s.update(&mut Ctx { game, assets });
    s
}

pub(super) fn frame(s: &mut MapScreen, game: &mut Game, assets: &Assets) -> Canvas {
    let mut c = Canvas::new(assets.frame_w as usize, CANVAS_H as usize);
    c.origin = Frame::wide_origin(assets.frame_w);
    s.draw(&Ctx { game, assets }, &mut c);
    c
}

/// Every tile's middle is picked where it is drawn, and its county with it. Ablations, run: `in_plane`
/// left out of `pick_tile`; out of `county_at`; `on_map` by the plane's clip.
#[test]
fn a_click_zoomed_out_picks_the_tile_drawn_there() {
    let (mut game, mut assets) = world!();
    for w in WINDOWS {
        window(&mut assets, w);
        game.prefs.map_zoomed_out = true;
        let mut s = at((40, 20), &mut game, &assets);
        s.ensure(&Ctx { game: &mut game, assets: &assets });
        assert_eq!((s.pick_tile(PANEL_X, 200), s.county_at(PANEL_X, 200)), (None, 0), "{w:?}: the panel's first column");
        let (mut shown, mut picked, map) = (0, 0, &game.kingdom.campaign.map);
        for (tx, ty) in (0..64).flat_map(|x| (0..64).map(move |y| (x, y))) {
            let Some((cx, cy)) = campaign::tile_centre(s.view, &s.zoom, tx, ty) else { continue };
            let (x, y) = (s.zoom.ratio.to_frame(cx), s.zoom.ratio.to_frame(cy));
            if !s.on_map(x, y) {
                continue;
            }
            assert_eq!(s.pick_tile(x, y), Some((tx as u8, ty as u8)), "{w:?} at ({x}, {y})");
            // A tree or a tower in front can cover the middle.
            let t = l2_kingdom::map::index(tx as u8, ty as u8);
            shown += 1;
            picked += usize::from(map.county[t] & 0x1F == s.county_at(x, y) & 0x1F);
        }
        assert!(shown > 300 && picked * 10 > shown * 9, "{w:?}: {picked} counties of {shown}");
    }
}

/// Each art pixel of the near view is one pixel of the plane, and the plane shows over the whole map.
/// Ablation, run: `fine_claim_at` left out of `draw`.
#[test]
fn zoomed_out_the_near_art_is_drawn_whole_on_the_finer_plane() {
    let (mut game, mut assets) = world!();
    for w in WINDOWS {
        window(&mut assets, w);
        game.prefs.map_zoomed_out = false;
        let mut near = at((40, 20), &mut game, &assets);
        let close = frame(&mut near, &mut game, &assets);
        assert!(!close.has_fine(), "{w:?}: zoomed in, the frame as it was");
        game.prefs.map_zoomed_out = true;
        let mut s = at((40, 20), &mut game, &assets);
        let c = frame(&mut s, &mut game, &assets);
        let f = c.fine.iter().chain(&c.field).find(|f| f.on.contains(&true)).expect("a plane is shown");
        assert_eq!(f.ratio, Ratio::zoomed(w.1), "{w:?}");
        let shown = (CANVAS_H - TOP_BAR) * (PANEL_X - s.left());
        assert_eq!(f.on.iter().filter(|&&b| b).count() as i32, shown, "{w:?}");
        let (dx, dy) = {
            let place = |s: &MapScreen| campaign::cell_to_screen(s.view, &s.zoom, 60, 24);
            let (n, h) = (place(&near), place(&s));
            (h.0 - n.0, h.1 - n.1)
        };
        for (x, y) in (TOP_BAR..NEAR.bottom()).flat_map(|y| (10..PANEL_X).map(move |x| (x, y))) {
            if f.plane.at((x + dx) as usize, (y + dy) as usize) != close.at(x as usize, y as usize) {
                // The near view's first rows lack what stands below its foot.
                assert!(y > 380, "{w:?}: near ({x}, {y})");
            }
        }
    }
}

/// #638. Ablation, run: `keep_county` left false by the zoom.
#[test]
fn zooming_keeps_the_county_and_the_place_under_the_pointer() {
    let (mut game, mut assets) = world!();
    for w in WINDOWS {
        window(&mut assets, w);
        for (view, at_px) in [((40, 20), (100, 100)), ((40, 20), (400, 400)), ((88, 29), (20, 440)), ((10, 20), (630, 200))] {
            game.prefs.map_zoomed_out = false;
            let mut s = at(view, &mut game, &assets);
            s.animate(&mut Ctx { game: &mut game, assets: &assets });
            send(&mut s, Event::Pointer { x: at_px.0, y: at_px.1 }, &mut game, &assets);
            let (county, was) = (game.selected, s.view);
            let mut at_an_edge = false;
            for turn in 0..4 {
                let under = s.pick_tile(at_px.0, at_px.1);
                let before = s.view;
                send(&mut s, Z, &mut game, &assets);
                s.update(&mut Ctx { game: &mut game, assets: &assets });
                s.animate(&mut Ctx { game: &mut game, assets: &assets });
                assert_eq!(game.selected, county, "{w:?} {view:?} {at_px:?} turn {turn}");
                assert_ne!((before, s.zoom.ratio), (s.view, near_or_far(turn, w.1)), "{w:?}: the zoom changed");
                let held = [0, s.zoom.max_row()].contains(&s.view.row) || [0, s.zoom.max_col()].contains(&s.view.col);
                at_an_edge |= held;
                if let (Some(a), Some(b), false) = (under, s.pick_tile(at_px.0, at_px.1), held) {
                    let off = (i32::from(a.0) - i32::from(b.0)).abs().max((i32::from(a.1) - i32::from(b.1)).abs());
                    assert!(off <= 1, "{w:?} {view:?} {at_px:?} turn {turn}: {a:?} became {b:?}");
                }
            }
            if !at_an_edge {
                assert_eq!(s.view, was, "{w:?} {at_px:?}: out and in, twice");
            }
            s.scroll(Dir::E);
            s.scroll(Dir::E);
            assert!(!s.keep_county, "a scroll ends it");
        }
    }
}

/// The ratio the map had before key press `turn`.
fn near_or_far(turn: i32, k: u32) -> Ratio {
    if turn % 2 == 0 { Ratio::ONE } else { Ratio::zoomed(k) }
}

/// One county walk, near and zoomed out: the original's window in the middle of the view picks it.
/// Ablation, run: `original_view` with the drawn row zoomed out.
#[test]
fn scrolling_zoomed_out_selects_the_county_in_the_middle() {
    let (mut game, mut assets) = world!();
    window(&mut assets, (853, 2));
    let mut walks = Vec::new();
    for out in [false, true] {
        game.prefs.map_zoomed_out = out;
        let mut s = at((60, 20), &mut game, &assets);
        game.selected = 3;
        let mut seen = Vec::new();
        for (dir, n) in [(Dir::N, 14), (Dir::E, 10), (Dir::S, 30)] {
            for i in 0..n {
                // A step zoomed out is two near ones.
                if !out || i % 2 == 1 {
                    s.scroll(dir);
                }
                s.animate(&mut Ctx { game: &mut game, assets: &assets });
            }
            seen.push((game.selected, s.original_view()));
        }
        walks.push(seen);
    }
    assert_eq!(walks[0], walks[1]);
}

/// Ablations, run: `smaller` true; the `NEAR.id` test dropped; `Campaign` out of `ScreenId::takes_wheel`.
#[test]
fn the_wheel_and_z_zoom_only_the_near_map_where_a_smaller_size_exists() {
    let (mut game, mut assets) = (Game::new(1), Assets::placeholder());
    let mut m = crate::screen::Machine::new(ScreenId::Campaign);
    let mut turn = |m: &mut crate::screen::Machine, e: Event, game: &mut Game, k: u32| {
        assets.window_scale = k;
        m.handle(e, &mut Ctx { game, assets: &assets });
        game.prefs.map_zoomed_out
    };
    assert!(!turn(&mut m, Event::Wheel(-1), &mut game, 1), "under 1280x960 there is no smaller size");
    assert!(!turn(&mut m, Z, &mut game, 1));
    assert!(!turn(&mut m, Event::Wheel(1), &mut game, 2), "in is where it is");
    assert!(turn(&mut m, Event::Wheel(-3), &mut game, 2));
    assert!(turn(&mut m, Event::Wheel(-1), &mut game, 2), "out is as far as it goes");
    let mut over = crate::screen::Machine::new(ScreenId::Campaign);
    over.push(ScreenId::Court);
    assert!(turn(&mut over, Event::Wheel(1), &mut game, 2), "under a page the map keeps its size");
    assert!(!turn(&mut m, Event::Wheel(1), &mut game, 2));
    let mut s = MapScreen::new();
    s.toggle_zoom(&mut Ctx { game: &mut game, assets: &assets });
    send(&mut s, Z, &mut game, &assets);
    assert!(!game.prefs.map_zoomed_out, "the original's far map has no second size");
}

/// The far map and back, and a changed setting under it. Ablation, run: `saved` left alone by `fit`.
#[test]
fn the_far_map_comes_back_to_the_size_chosen() {
    let (mut game, mut assets) = world!();
    window(&mut assets, (853, 3));
    game.prefs.map_zoomed_out = true;
    let mut s = at((40, 20), &mut game, &assets);
    let was = (s.view, s.zoom);
    s.toggle_zoom(&mut Ctx { game: &mut game, assets: &assets });
    assert!(!frame(&mut s, &mut game, &assets).has_fine(), "the far map is drawn on the frame");
    s.toggle_zoom(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!((s.view, s.zoom), was);
    s.toggle_zoom(&mut Ctx { game: &mut game, assets: &assets });
    game.prefs.map_zoomed_out = false;
    s.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(game.map_near_view, Some((40, 20)), "a save keeps the original's row and column");
    s.toggle_zoom(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!((s.original_view(), s.zoom.ratio), (Viewport::new(40, 20), Ratio::ONE));
    assert_eq!(s.view, s.centred_view(&s.zoom, 40));
}

/// The far map's round trip ends the county hold, and a fade holds the size. Ablations, run: `keep_county` left
/// by `show_far_at`; `held` false in `refit`; `held` without its ratio test.
#[test]
fn the_far_map_ends_the_hold_and_a_fade_keeps_the_size() {
    let (mut game, mut assets) = world!();
    window(&mut assets, (853, 2));
    game.prefs.map_zoomed_out = false;
    let mut s = at((40, 20), &mut game, &assets);
    send(&mut s, Z, &mut game, &assets);
    assert!(s.keep_county);
    s.toggle_zoom(&mut Ctx { game: &mut game, assets: &assets });
    s.toggle_zoom(&mut Ctx { game: &mut game, assets: &assets });
    assert!(!s.keep_county, "the county in view is selected again [V] (C314)");
    s.fading = Some(Fading { phase: 1, status: String::new() });
    game.prefs.map_zoomed_out = false;
    s.refit(&game, &assets);
    assert_eq!(s.ratio, Ratio::zoomed(2), "the old art is still up");
    game.prefs.map_zoomed_out = true;
    window(&mut assets, (853, 3));
    s.refit(&game, &assets);
    assert_eq!(s.ratio, Ratio::zoomed(3), "a new window scale applies in a fade");
    s.fading = None;
    game.prefs.map_zoomed_out = false;
    s.refit(&game, &assets);
    assert_eq!(s.ratio, Ratio::ONE);
}

/// Out and in again is where it was, with the pointer on any column or row. Ablation, run: ties rounded
/// the same way in both directions; `area` from `map_in_frame`.
#[test]
fn out_and_in_again_is_the_same_view_wherever_the_pointer_is() {
    let (mut game, mut assets) = world!();
    for w in WINDOWS.into_iter().filter(|w| w.0 < 1000) {
        window(&mut assets, w);
        for (x, y) in (0..120).map(|i| (200 + i, 200 + i)).chain([(PANEL_X + 50, 200), (200, 476)]) {
            game.prefs.map_zoomed_out = false;
            let mut s = at((50, 22), &mut game, &assets);
            let was = s.view;
            send(&mut s, Event::Pointer { x, y }, &mut game, &assets);
            send(&mut s, Z, &mut game, &assets);
            send(&mut s, Z, &mut game, &assets);
            assert_eq!(s.view, was, "{w:?} at ({x}, {y})");
        }
    }
}
