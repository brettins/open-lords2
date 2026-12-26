//! Issue 205: a Modern icon is its whole unit, with a pip a figure and the held ones lit.
//! `[I]` ours; the plate is `FUN_004238B8`'s and its number `FUN_004239D5`'s.

use super::*;
use l2_game::game::BattleControls;
use l2_game::shell::{font, Pen};

const WIDE: usize = 853;

/// The first tile's 45 x 50 plate, in a wide frame, with one man held or his whole unit.
fn tile(assets: &Assets, whole: bool) -> (Vec<u8>, u32) {
    let (mut g, mut m) = staged(30, &[(Troop::Peasants, 8)], &[(Troop::Peasants, 8)], |(x, y)| {
        (x as i32 - 4, y as i32 - 6)
    });
    g.prefs.battle_controls = BattleControls::Modern;
    let man = human_figure(&g);
    let at = pixel(live(&g), (live(&g).runner.fighters[man].x, live(&g).runner.fighters[man].y));
    click_at(&mut m, &mut g, assets, at);
    if whole {
        send(&mut m, &mut g, assets, Event::DoubleClick { x: at.0, y: at.1 });
    }
    assert_eq!(live(&g).sel.len(), if whole { 8 } else { 1 });
    let mut canvas = Canvas::new(WIDE, 480);
    paint(&mut m, &mut g, assets, &mut canvas);
    (crop(&canvas, (WIDE - 640) as i32), live(&g).banner_tiles()[0].1)
}

fn crop(canvas: &Canvas, dx: i32) -> Vec<u8> {
    let r = bf::BANNERS_FEW.rect(0);
    let from = |y: i32| y as usize * canvas.width + (r.x + dx) as usize;
    (r.y..r.y + r.h).flat_map(|y| &canvas.pixels[from(y)..from(y) + r.w as usize]).copied().collect()
}

/// Ablate `i < held` in `draw_pips`: both icons read as whole.
#[test]
fn an_icon_has_a_pip_a_figure_and_lights_the_held_ones() {
    let Some((assets, platform)) = install() else {
        l2_testkit::skip!("no game install, so no Misc_bat.PL8 to draw the plates from");
    };
    let sheet = crate::column::sheet(&platform);
    let r = bf::BANNERS_FEW.rect(0);
    let mut bare = Canvas::screen();
    bare.blit(&sheet.frame(0).expect("the column"), 0x1E0, 0xB8);
    bare.blit(&sheet.frame(bf::BANNERS_FEW.frame).expect("the peasants' plate"), r.x, r.y);
    let p = Pen {
        assets: &assets.shell,
        ink: &assets.ink,
        chrome: assets.chrome.as_ref(),
        shadow: Some(font::SHADOW),
        caps: None,
    };
    for (whole, lit) in [(true, 8), (false, 1)] {
        let (drawn, men) = tile(&assets, whole);
        let mut want = bare.clone();
        p.body(&mut want, r.x + 0x14, r.y + 2, &men.to_string(), font::TEXT);
        want.fill_rect(r.x + 2, r.y + 43, 8 * 5 + 1, 5, 0x3F);
        for i in 0..8 {
            want.fill_rect(r.x + 3 + i * 5, r.y + 44, 4, 3, if i < lit { 0x20 } else { 0x35 });
        }
        assert!(drawn == crop(&want, 0), "whole: {whole}");
    }
}
