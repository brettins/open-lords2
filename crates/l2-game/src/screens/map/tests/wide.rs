//! C282: the campaign map over a frame wider than 640.

use super::super::*;
use l2_view::canvas::HEIGHT;

macro_rules! world {
    () => {{
        let Some(dir) = l2_testkit::install_dir() else {
            l2_testkit::skip!("no game install, so there are no assets to draw with");
        };
        let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
        let assets = crate::game::Assets::art(&platform.vfs).expect("assets load");
        let save = l2_testkit::england!();
        let game = crate::scenario::from_save(&save, l2_kingdom::tables::Tables::DEFAULT)
            .expect("the fixture loads");
        (game, assets)
    }};
}

/// C282: as `Machine::draw` places a `Frame::Wide` screen: its 640 at the right edge.
fn paint(s: &mut MapScreen, game: &mut crate::Game, assets: &crate::game::Assets) -> Canvas {
    let fw = assets.frame_w;
    let mut c = Canvas::new(fw as usize, HEIGHT);
    c.origin = Frame::wide_origin(fw);
    s.draw(&Ctx { game, assets }, &mut c);
    c
}

/// C282, #345: the far view keeps its columns; the near view's original 8 move to the middle of the
/// wider view, `dx` further east than C282 left them. Ablation, run: drop `moved` from
/// `MapScreen::fit` and the far view's right 640 columns show the map six columns further west.
#[test]
fn widening_keeps_the_original_columns_and_adds_map_to_their_left() {
    for zoom in [NEAR.id, FAR.id] {
        let (mut game, mut assets) = world!();
        let mut s = MapScreen::new();
        if zoom == FAR.id {
            s.toggle_zoom(&mut Ctx { game: &mut game, assets: &assets });
        }
        let narrow = paint(&mut s, &mut game, &assets);
        let titles = menubar::titles(&Ctx { game: &mut game, assets: &assets });
        assets.frame_w = 960;
        let wide = paint(&mut s, &mut game, &assets);
        let dx = if zoom == NEAR.id { (s.zoom.shift(&NEAR) - (s.zoom.cols - NEAR.cols) / 2) * NEAR.pitch } else { 0 };
        let rows = if zoom == FAR.id { 0..FAR.bottom() as usize } else { 0..HEIGHT };
        for y in rows {
            for x in 1..CANVAS_W as usize {
                if zoom == FAR.id && x < PANEL_X as usize {
                    continue; // the whole map, re-centred
                }
                if x < PANEL_X as usize && y >= NEAR.bottom() as usize {
                    continue; // #165: the wide near view runs on to the frame's last line
                }
                // C296: the titles move to the frame's left edge; their glyphs
                // overhang the hit box one row up and three down.
                let (xi, yi) = (x as i32, y as i32);
                if titles.iter().any(|r| (r.x..r.x + r.w).contains(&xi) && (r.y - 1..r.y + r.h + 3).contains(&yi)) {
                    continue;
                }
                let on_map = x < PANEL_X as usize && (TOP_BAR..NEAR.bottom()).contains(&(y as i32));
                if on_map && x as i32 + dx >= PANEL_X {
                    continue;
                }
                let at = if on_map { x + dx as usize } else { x };
                assert_eq!(wide.at(x, y), narrow.at(at, y), "zoom {zoom} at ({x}, {y})");
            }
        }
        let mut seen = [false; 256];
        for y in 40..400 {
            for x in -320..0 {
                seen[wide.pixels[y * 960 + (x + 320) as usize] as usize] = true;
            }
        }
        let colours = seen.iter().filter(|&&b| b).count();
        assert!(colours > 16, "zoom {zoom}: the new columns are map, {colours} colours");
    }
}

/// C282: the new columns pick counties: a wide view at column `c` holds, 60 * shift
/// pixels further left, what a 640 view at column `c` holds.
#[test]
fn a_county_in_the_new_columns_is_the_one_a_narrow_view_has_there() {
    let (mut game, mut assets) = world!();
    assets.frame_w = 960;
    let mut wide = MapScreen::new();
    paint(&mut wide, &mut game, &assets);
    let dx = wide.zoom.shift(&NEAR) * NEAR.pitch;
    assert_eq!(dx, 360, "320 columns is six whole tiles");
    let mut narrow = MapScreen::new();
    narrow.view = wide.view;
    narrow.opened = true;
    assets.frame_w = CANVAS_W;
    paint(&mut narrow, &mut game, &assets);
    let mut counties = 0;
    for y in (40..400).step_by(7) {
        for x in (-320..PANEL_X - dx).step_by(7) {
            let c = wide.county_at(x, y);
            assert_eq!(c, narrow.county_at(x + dx, y), "at ({x}, {y})");
            counties += usize::from(c != 0 && x < 0);
        }
    }
    assert!(counties > 100, "the new columns hold counties: {counties} picks");
}

/// C282, C285: in a 960 frame the edges are columns 0 and 959, and the original x 0 (column 320)
/// is not one. Ablation, run: `Machine::scroll_dir` passes `(fw - CANVAS_W, fw)` for `shown` and
/// the column 1 row fails.
#[test]
fn the_frames_edges_are_the_only_edges() {
    let mut game = crate::Game::new(1);
    let mut assets = crate::game::Assets::placeholder();
    assets.frame_w = 960;
    let mut m = crate::screen::Machine::new(ScreenId::Campaign);
    for (x, want) in [(0, Some(Dir::W)), (1, None), (320, None), (959, Some(Dir::E))] {
        m.handle(Event::Pointer { x, y: 240 }, &mut Ctx { game: &mut game, assets: &assets });
        assert_eq!(m.scroll_dir(&game, assets.frame_w), want, "frame column {x}");
    }
}
