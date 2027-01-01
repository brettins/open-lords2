//! C291: the zoomed-out battlefield, 16-pixel cells on the frame.

use super::*;
use l2_game::input::Key;

fn painted(far: bool) -> Option<Canvas> {
    painted_at(far, 640, 2)
}

fn painted_at(far: bool, frame_w: i32, scale: u32) -> Option<Canvas> {
    let (mut assets, _) = install()?;
    (assets.frame_w, assets.window_scale) = (frame_w, scale);
    let (mut g, mut m) = staged(30, &[(Troop::Swordsmen, 20)], &[(Troop::Peasants, 20)], |(x, y)| {
        (x as i32 - 7, y as i32 - 7)
    });
    g.prefs.battle_zoomed_out = far;
    send(&mut m, &mut g, &assets, Event::Pointer { x: 540, y: 300 });
    let mut canvas = Canvas::new(frame_w as usize, 480);
    paint(&mut m, &mut g, &assets, &mut canvas);
    Some(canvas)
}

/// C291. Zoomed out, the camera's 15 x 14 window is the 32-pixel picture, pixel for
/// pixel, in the plane at twice the frame's pixels, in the middle of the field, and
/// what is round it is ground. Ablation, run: `draw_field` painting the frame and not
/// the plane leaves the plane bare and the window differs at every pixel.
#[test]
fn zoomed_out_the_window_is_the_32_pixel_picture_at_twice_the_frame() {
    let (Some(near), Some(mut far)) = (painted(false), painted(true)) else {
        l2_testkit::skip!("no game install, so no battlefield art");
    };
    assert!(far.has_fine() && !near.has_fine());
    let w = l2_view::scene::Wide::far(640);
    let (wx, wy) = (w.x(0) as usize, w.y(0) as usize);
    let plane = far.fine_plane().clone();
    let at = |c: &Canvas, x: usize, y: usize| c.pixels[y * c.width + x];
    for y in 0..(FIELD_Y1 - FIELD_Y0) as usize {
        for x in 0..FIELD_X1 as usize {
            assert_eq!(at(&plane, wx + x, wy + y), at(&near, x, FIELD_Y0 as usize + y), "window ({x}, {y})");
        }
    }
    let bare = (48..944).flat_map(|y| (0..960).map(move |x| (x, y))).filter(|&(x, y)| at(&plane, x, y) == 0);
    assert!(bare.count() < 100, "the columns and rows round the window are ground");
    assert_eq!(at(&far, 100, 100), at(&plane, 200, 200), "the frame keeps a sample of each block");
    for y in 0..480 {
        for x in 480..640 {
            assert_eq!(at(&far, x, y), at(&near, x, y), "panel ({x}, {y})");
        }
    }
}

/// C291: Z in the battle flips `Prefs::battle_zoomed_out` and the picture with it,
/// in both control schemes. Ablation, run: without the Z arm neither scheme zooms.
#[test]
fn z_zooms_the_battlefield_out_and_back_in_either_scheme() {
    let Some((mut assets, _)) = install() else {
        l2_testkit::skip!("no game install, so no battlefield art");
    };
    (assets.frame_w, assets.window_scale) = (640, 2);
    for scheme in [l2_game::game::BattleControls::Classic, l2_game::game::BattleControls::Modern] {
        let (mut g, mut m) = staged(30, &[(Troop::Swordsmen, 20)], &[(Troop::Peasants, 20)], |(x, y)| {
            (x as i32 - 7, y as i32 - 7)
        });
        g.prefs.battle_controls = scheme;
        let mut canvas = Canvas::new(640, 480);
        send(&mut m, &mut g, &assets, Event::KeyDown(Key::Char('Z')));
        assert!(g.prefs.battle_zoomed_out, "{scheme:?}");
        paint(&mut m, &mut g, &assets, &mut canvas);
        assert!(canvas.has_fine(), "{scheme:?}: zoomed out");
        assert!(live(&g).wide.is_far(), "{scheme:?}: the hit tests zoomed with it");
        send(&mut m, &mut g, &assets, Event::KeyDown(Key::Char('Z')));
        paint(&mut m, &mut g, &assets, &mut canvas);
        assert!(!g.prefs.battle_zoomed_out && !canvas.has_fine() && !live(&g).wide.is_far(), "{scheme:?}: back");
    }
}

/// #300: in a network game the zoom is the host's on every seat: the picture follows
/// `Roster::far_battles`, and Z changes nothing and says why.
/// Ablations, run: the `lockstep` arm of `Game::battle_zoomed_out`; the `lockstep`
/// return in the Z arm; the `Battlefield` test of `Machine::network_battle_zoomed_out`.
#[test]
fn a_network_battle_is_fought_at_the_hosts_zoom_and_z_does_not_move_it() {
    let Some((mut assets, _)) = install() else {
        l2_testkit::skip!("no game install, so no battlefield art");
    };
    (assets.frame_w, assets.window_scale) = (640, 2);
    let (mut g, mut m) = staged(30, &[(Troop::Swordsmen, 20)], &[(Troop::Peasants, 20)], |(x, y)| {
        (x as i32 - 7, y as i32 - 7)
    });
    g.net.lockstep = true;
    g.net.roster.far_battles = true;
    let mut canvas = Canvas::new(640, 480);
    send(&mut m, &mut g, &assets, Event::KeyDown(Key::Char('Z')));
    paint(&mut m, &mut g, &assets, &mut canvas);
    assert!(!g.prefs.battle_zoomed_out, "the player's own choice is untouched");
    assert!(canvas.has_fine() && live(&g).wide.is_far(), "the host's zoom is drawn");
    // #639: a seat whose realm is not in the battle stays on the map, at its own scale.
    assert!(m.network_battle_zoomed_out(&g) && !Machine::new(ScreenId::Campaign).network_battle_zoomed_out(&g));
    let said = g.net.notice.as_ref().map(|(s, _)| s.as_str());
    assert_eq!(said, Some(l2_game::screens::battlefield::ZOOM_HELD));
}

/// #639: at 2560x1440 the zoomed-out field is the 32-pixel picture at 2 screen pixels to one of
/// the art's, the frame's rows and columns meeting it with no gap. Ablation, run: `Ratio::zoomed`
/// giving `FINE` at 3 averages the plane, and the first block is not one colour.
#[test]
fn at_three_to_one_the_field_is_the_art_at_two_screen_pixels() {
    let (Some(near), Some(far)) = (painted_at(false, 853, 3), painted_at(true, 853, 3)) else {
        l2_testkit::skip!("no game install, so no battlefield art");
    };
    let grey = l2_formats::Palette::from_entries(std::array::from_fn(|i| [i as u8, 0, 0]));
    let mut screen = vec![0u8; 2559 * 1440 * 4];
    far.to_rgba_at(&grey, 3, &mut screen);
    let at = |x: i32, y: i32| screen[(y as usize * 2559 + x as usize) * 4];
    let (n, w) = (l2_view::scene::Wide::of(853), l2_view::scene::Wide::at(853, l2_view::fine::Ratio::zoomed(3)));
    for y in 0..FIELD_Y1 - FIELD_Y0 {
        for x in 0..FIELD_X1 {
            let art = near.pixels[(n.y(0) + y) as usize * 853 + (n.x(0) + x + 213) as usize];
            let (sx, sy) = ((w.x(0) + x) * 2 + 213 * 3, (w.y(0) + y) * 2);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                assert_eq!(at(sx + dx, sy + dy), art, "art pixel ({x}, {y})");
            }
        }
    }
    let bare = (72..1440).flat_map(|y| (0..2079).map(move |x| (x, y))).filter(|&(x, y)| at(x, y) == 0).count();
    assert!(bare < 400, "{bare} bare pixels: the field stops short of the bar, the panel or an edge");
}

/// #639: with one screen pixel to the frame's one, Z and a zoom chosen earlier leave the field at full size.
/// Ablations, run: the `window_scale` return in the Z arm; `Ratio::zoomed` giving `FINE` at 1.
#[test]
fn a_window_too_small_for_whole_pixels_does_not_zoom_out() {
    let Some((mut assets, _)) = install() else {
        l2_testkit::skip!("no game install, so no battlefield art");
    };
    (assets.frame_w, assets.window_scale) = (640, 1);
    let (mut g, mut m) = staged(30, &[(Troop::Swordsmen, 20)], &[(Troop::Peasants, 20)], |(x, y)| {
        (x as i32 - 7, y as i32 - 7)
    });
    send(&mut m, &mut g, &assets, Event::KeyDown(Key::Char('Z')));
    assert!(!g.prefs.battle_zoomed_out, "Z kept a choice that shows nothing");
    g.prefs.battle_zoomed_out = true;
    let mut canvas = Canvas::new(640, 480);
    paint(&mut m, &mut g, &assets, &mut canvas);
    assert!(!canvas.has_fine() && !live(&g).wide.is_far());
}
