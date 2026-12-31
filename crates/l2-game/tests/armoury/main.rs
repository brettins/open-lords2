//! `crates/l2-game/tests/military/main.rs` walks the whole verb on
//! `Assets::placeholder`, picture agree in. This file is the other half: **the hit map and the sprites
//! picture agree in. This file is the other half: **the hit map and the sprites
//! it is supposed to sit on, out of the install.** `docs/decisions.md` C58 —
//! every campaign-map test on this project ran on the placeholder once, and a
//! near-miss reached a player three times.


use std::path::PathBuf;

use l2_game::game::Assets;
use l2_game::input::Rect;
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::Game;
use l2_view::Canvas;

fn install() -> Option<PathBuf> {
    l2_testkit::install_dir()
}

macro_rules! world {
    () => {{
        let Some(dir) = install() else {
            l2_testkit::skip!("no game install, so there is no armoury to walk into");
        };
        let platform =
            l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
        let assets = Assets::load(&platform.vfs).expect("assets load");
        let save = l2_testkit::england!();
        let game = scenario::from_save(&save, Tables::DEFAULT).expect("the fixture loads");
        (game, assets)
    }};
}

mod hit_map;
mod rack;
mod animation;

fn own_county(g: &Game) -> u8 {
    (1..=g.kingdom.county_count as u8)
        .find(|&id| g.is_players(id))
        .expect("the local player holds a county")
}

/// The Raise an army screen's first `update` seeds the levy the armoury reads.
fn open_levy(g: &mut Game, a: &Assets, county: u8) {
    Machine::new(ScreenId::RaiseArmy(county)).update(&mut Ctx { game: g, assets: a });
    assert_eq!(g.levy.county, county);
}

fn frame(m: &mut Machine, g: &mut Game, a: &Assets) -> Canvas {
    let mut c = Canvas::screen();
    let ctx = Ctx { game: g, assets: a };
    m.draw(&ctx, &mut c);
    c
}

fn grid_box(a: &Assets, weapon: u8) -> Option<Rect> {
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for y in (0..480).step_by(8) {
        for x in (0..640).step_by(8) {
            if a.shell.armoury_grid(x, y) == Some(weapon) {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 8);
                y1 = y1.max(y + 8);
            }
        }
    }
    (x1 > x0).then(|| Rect::new(x0, y0, x1 - x0, y1 - y0))
}

