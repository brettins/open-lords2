//! C286: the battlefield over a frame wider than 640.

use super::*;

/// The battle as the machine places it in a frame `fw` wide.
fn painted(fw: usize) -> Option<Canvas> {
    painted_after(fw, fw)
}

/// Fitted at `fitted`, then painted at `fw` with nothing refitting it, as under a box.
fn painted_after(fitted: usize, fw: usize) -> Option<Canvas> {
    let (mut assets, _) = install()?;
    assets.frame_w = fitted as i32;
    let (mut g, mut m) = staged(30, &[(Troop::Swordsmen, 20)], &[(Troop::Peasants, 20)], |(x, y)| {
        (x as i32 - 7, y as i32 - 7)
    });
    // A pointer over the panel fits the field without a tick of the battle.
    send(&mut m, &mut g, &assets, Event::Pointer { x: fitted as i32 - 100, y: 300 });
    assets.frame_w = fw as i32;
    let mut canvas = Canvas::new(fw, 480);
    paint(&mut m, &mut g, &assets, &mut canvas);
    Some(canvas)
}

/// C286. The original 15 columns draw what they drew at 640, in the field's middle,
/// and the panel keeps the right edge. Ablation, run: `side` 0 in `Wide::of` puts the
/// window at the field's left edge and the columns compared show other cells.
#[test]
fn a_wide_field_shows_the_original_window_in_its_middle_and_more_either_side() {
    let (Some(narrow), Some(wide)) = (painted(640), painted(960)) else {
        l2_testkit::skip!("no game install, so no battlefield art");
    };
    let window = 160; // frame x of the camera's column: 320 + `Wide::of(960).shift`
    let px = |c: &Canvas, x: usize, y: usize| c.pixels[y * c.width + x];
    for y in FIELD_Y0 as usize..FIELD_Y1 as usize {
        for x in 64..416 {
            assert_eq!(px(&wide, window + x, y), px(&narrow, x, y), "field ({x}, {y})");
        }
        for x in 480..640 {
            assert_eq!(px(&wide, 320 + x, y), px(&narrow, x, y), "panel ({x}, {y})");
        }
    }
    let black = (40..440).flat_map(|y| (0..window).map(move |x| (x, y))).filter(|&(x, y)| px(&wide, x, y) == 0);
    assert!(black.count() < 100, "the new columns are ground, not the clear");
}

/// C286: Wide screen turned off from Options mid-battle; the battle under the box is
/// not refitted, yet draws at the frame it is given.
/// Ablation, run: `camera_at` reading `self.wide` draws the 960 window 160 columns left.
#[test]
fn a_battle_under_a_box_draws_at_the_frames_width_not_its_last_fit() {
    let (Some(fresh), Some(stale)) = (painted(640), painted_after(960, 640)) else {
        l2_testkit::skip!("no game install, so no battlefield art");
    };
    assert!(fresh.pixels == stale.pixels, "the 640 picture after a 960 fit");
}
