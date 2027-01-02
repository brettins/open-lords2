//! C469: the county map round a small bar and a small side panel.

use super::super::*;
use super::zoomed_out::{at, frame, window, world};
use crate::game::{Assets, Game};
use crate::screen::nav::Nav;
use l2_view::fine::Ratio;

const WINDOWS: [(i32, u32); 4] = [(960, 2), (853, 3), (960, 4), (640, 2)];

/// Each size of bar and panel on each window, with the map near and zoomed out.
fn each(mut f: impl FnMut(Nav, &mut Game, &Assets)) {
    let Some((mut game, mut assets)) = world() else { l2_testkit::skip!("no game install or no battle-before.sav") };
    for w in WINDOWS {
        window(&mut assets, w);
        for (menus, panel, out) in (1..8).map(|i| (i & 1 != 0, i & 2 != 0, i & 4 != 0)).filter(|n| n.0 || n.1) {
            (game.prefs.small_menus, game.prefs.small_panel, game.prefs.map_zoomed_out) = (Some(menus), panel, out);
            let nav = Nav::of(&game, &assets);
            f(nav, &mut game, &assets);
        }
    }
}

/// Every tile's middle that shows is picked there, also where the original has its bar or panel, and none under
/// the small or moved ones. Ablation, run: `UNDER` left on in `in_plane`.
#[test]
fn a_click_picks_the_tile_drawn_there_round_a_small_bar_and_panel() {
    each(|nav, game, assets| {
        let side = Frame::wide_origin(assets.frame_w);
        for far in [false, true] {
            let mut s = at((40, 20), game, assets);
            s.ensure(&Ctx { game, assets });
            if far {
                s.toggle_zoom(&mut Ctx { game, assets });
            }
            let (mut shown, mut under) = (0, 0);
            for (tx, ty) in (0..64).flat_map(|x| (0..64).map(move |y| (x, y))) {
                let Some((cx, cy)) = campaign::tile_centre(s.view, &s.zoom, tx, ty) else { continue };
                let (x, y) = (s.zoom.ratio.to_frame(cx), s.zoom.ratio.to_frame(cy));
                if !(-side..640).contains(&x) || !(0..s.map_in_frame().y1).contains(&y) {
                    continue;
                }
                let (ax, ay) = nav.for_map(x + side, y);
                let covered = nav.on_panel(x + side, y).is_some() || y < nav.bar_h();
                let want = (!covered).then_some((tx as u8, ty as u8));
                assert_eq!(s.pick_tile(ax, ay), want, "{nav:?} far {far} at ({x}, {y})");
                shown += usize::from(!covered);
                under += usize::from(!covered && ay >= crate::screen::nav::UNDER);
            }
            assert!(shown > 100 && (far || under > 0), "{nav:?} far {far}: {shown} shown, {under} under the old panel or bar");
            s.set_zoom(&mut Ctx { game, assets }, NEAR);
        }
    });
}

/// The view's cells reach the frame's right edge, and its last columns scroll clear of the panel.
/// Ablations, run: `spill` 0 in `Zoom::laid`; `self.spill` out of `max_col`.
#[test]
fn the_map_fills_the_room_and_its_east_edge_comes_clear_of_the_panel() {
    each(|nav, game, assets| {
        let s = at((40, 20), game, assets);
        let (z, r) = (s.zoom, s.zoom.ratio);
        let right = z.view_x + z.cols * z.pitch;
        assert!(right >= r.to_plane_up(640), "{nav:?}: {right}");
        let last = campaign::cell_to_screen(Viewport::new(0, z.max_col()), &z, 0, 63).0 + z.tile_w;
        let panel = r.to_plane_up(nav.around().east);
        assert!((panel - z.pitch..=panel).contains(&last), "{nav:?}: column 63 ends at {last} of {panel}");
    });
}

/// A scrolled view's kept picture is the one a fresh view draws. Ablation, run: `edges`'s `clip.x1 + dx` strip.
#[test]
fn a_scrolled_view_keeps_the_picture_a_fresh_one_draws() {
    each(|nav, game, assets| {
        let mut s = at((60, 24), game, assets);
        frame(&mut s, game, assets);
        for dir in [Dir::E, Dir::SE, Dir::N, Dir::W, Dir::SW] {
            s.scroll(dir);
            let kept = frame(&mut s, game, assets);
            s.lay_planes();
            let fresh = frame(&mut s, game, assets);
            assert!(kept == fresh, "{nav:?} after {dir:?}");
        }
    });
}

/// The label on a switched industry stands by the click, also where the original has its panel.
/// Ablation, run: `on_the_map` out of `post_tip`'s place.
#[test]
fn a_switched_industrys_label_stands_by_the_click() {
    let mut seen = 0;
    each(|nav, game, assets| {
        if !nav.panel || game.prefs.map_zoomed_out {
            return;
        }
        let side = Frame::wide_origin(assets.frame_w);
        let own = |game: &mut Game, s: &MapScreen, x, y| {
            let p = s.pick_at(&Ctx { game, assets }, x, y);
            p.is_some_and(|p| p.unit == 0 && p.flags & l2_kingdom::map::flags::SETTLEMENT != 0 && game.is_players(p.county) && industry::map_toggle_for_graphic(p.graphic).is_some())
        };
        for view in (0..96).step_by(6).flat_map(|r| (0..48).step_by(3).map(move |c| (r, c))) {
            let mut s = at(view, game, assets);
            s.ensure(&Ctx { game, assets });
            let places = (40..440).step_by(12).flat_map(|y| (480..assets.frame_w - side).step_by(12).map(move |x| (x, y)));
            let hit = places.map(|(x, y)| (nav.for_map(x + side, y), y)).find(|&((ax, ay), _)| ay >= crate::screen::nav::UNDER && own(game, &s, ax, ay));
            let Some(((x, ay), y)) = hit else { continue };
            let mut g = game.clone();
            (g.prefs.castle_opens, g.messages) = (false, Default::default());
            for e in [Event::Pointer { x, y: ay }, Event::Click { x, y: ay }, Event::Release { x, y: ay }] {
                s.handle(e, &mut Ctx { game: &mut g, assets });
            }
            if g.messages.is_open() || g.messages.tip_at() != (0, 0) {
                assert_eq!(g.messages.tip_at().1, y, "{nav:?} {view:?}");
                seen += 1;
                return;
            }
        }
    });
    assert!(seen > 0 || world().is_none(), "no industry of the player's under the old panel");
}

/// The bar is 12 rows high at half, 16 at two thirds, 24 at Normal. Ablation, run: `to_frame` out of `bar_h`.
#[test]
fn a_small_bar_is_half_or_two_thirds_as_high() {
    each(|nav, _, _| {
        let want = match (nav.menus, nav.ratio == Ratio::FINE) {
            (false, _) => 24,
            (_, true) => 12,
            _ => 16,
        };
        assert_eq!(nav.around().top, want);
    });
}
