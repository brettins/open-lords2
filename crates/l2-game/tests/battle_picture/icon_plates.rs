//! Issue 205: a Modern icon is one man: his plate, his number and his strength marker.
//! `[I]` ours; the plate is `FUN_004238B8`'s, the number `FUN_004239D5`'s, the marker `FUN_004BE070`'s.

use super::*;
use l2_game::game::BattleControls;
use l2_game::input::Key;
use l2_game::shell::{font, Pen};

const WIDE: usize = 853;

/// The first icon's 45 x 50 plate, in a wide frame, with one man held after the whole army; and his men.
fn icon(assets: &Assets) -> (Vec<u8>, usize) {
    let (mut g, mut m) = staged(30, &[(Troop::Peasants, 100)], &[(Troop::Peasants, 8)], |(x, y)| {
        (x as i32 - 4, y as i32 - 6)
    });
    g.prefs.battle_controls = BattleControls::Modern;
    let mut canvas = Canvas::new(WIDE, 480);
    send(&mut m, &mut g, assets, Event::KeyDown(Key::F2));
    paint(&mut m, &mut g, assets, &mut canvas);
    assert!(live(&g).banner_layout(live(&g).sel.len()).size.0 < bf::BANNERS_FEW.size.0);
    let man = human_figure(&g);
    let at = pixel(live(&g), (live(&g).runner.fighters[man].x, live(&g).runner.fighters[man].y));
    click_at(&mut m, &mut g, assets, at);
    assert_eq!(live(&g).sel.len(), 1);
    paint(&mut m, &mut g, assets, &mut canvas);
    (crop(&canvas, (WIDE - 640) as i32), live(&g).banner_tiles()[0].1 as usize)
}

fn crop(canvas: &Canvas, dx: i32) -> Vec<u8> {
    let r = bf::BANNERS_FEW.rect(0);
    let from = |y: i32| y as usize * canvas.width + (r.x + dx) as usize;
    (r.y..r.y + r.h).flat_map(|y| &canvas.pixels[from(y)..from(y) + r.w as usize]).copied().collect()
}

/// Ablate the `selection_marker` blit in `IconPlates::draw`: no marker on the icon.
/// Ablate `self.key != key` (use `self.key.is_none()`): the small plate stays.
#[test]
fn an_icon_carries_its_man_s_number_and_strength_marker() {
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
    let (drawn, men) = icon(&assets);
    let number = men.to_string();
    p.body(&mut bare, r.x + 42 - p.body_width(&number), r.y + 2, &number, font::TEXT);
    let marker = sheet.frame((men << 2) + 0x2E).expect("size class 0's marker");
    let (w, h) = (marker.width as i32, marker.height as i32);
    bare.blit(&marker, r.x + (r.w - w) / 2, r.y + r.h - h - 2);
    assert!(drawn == crop(&bare, 0));
}
