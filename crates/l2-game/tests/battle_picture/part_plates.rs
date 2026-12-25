//! Issue 205: a Modern tile that holds part of its unit is grey and says of how many.
//! `[I]` ours; the plate is `FUN_004238B8`'s, the grey table `FUN_004B1310`'s.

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

/// Ablate `canvas.remap_rect` in `draw_banner_plates`: the part is in colour. Ablate `self.origin` in
/// `Canvas::remap_rect`: the grey box lands on the field. Ablate the `part_of` arm: no second line.
#[test]
fn a_part_held_tile_is_grey_and_counts_its_unit_and_a_whole_one_is_the_originals() {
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
    let palette = assets.shell.palette(l2_view::scene::TILE_PALETTE).expect("T32_bat1.256");
    let grey = l2_view::canvas::shade_table(palette);

    let (whole, all) = tile(&assets, true);
    let mut want = bare.clone();
    p.body(&mut want, r.x + 0x14, r.y + 2, &all.to_string(), font::TEXT);
    assert!(whole == crop(&want, 0), "a whole unit's tile is not the original's");

    let (part, held) = tile(&assets, false);
    assert_eq!(held * 8, all, "one figure of eight");
    let of = format!("/{all}");
    let mut want = bare.clone();
    want.remap(&grey);
    p.body(&mut want, r.x + 0x14, r.y + 2, &held.to_string(), 0x20);
    p.body(&mut want, r.x + 43 - p.body_width(&of), r.y + 34, &of, 0x20);
    assert!(part == crop(&want, 0), "a part tile is not grey with its men over the unit's");
}
