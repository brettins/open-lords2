use l2_game::game::Assets;
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::Game;

use super::{army, season, world};

fn assets() -> Assets {
    l2_testkit::install_dir()
        .and_then(|dir| l2_mods::Platform::builder().base(&dir).build().ok())
        .and_then(|p| Assets::load(&p.vfs).ok())
        .unwrap_or_else(Assets::placeholder)
}

/// `Msg_Pump` (`0x00472E46`) on the map's frames. `LORDS2_SHOT_DIR` set: the frame as `<name>.ppm`.
fn opens(g: &mut Game, a: &Assets, name: &str) -> Option<u16> {
    g.map_slot = 4;
    let mut m = Machine::new(ScreenId::Campaign);
    for _ in 0..8 {
        m.update(&mut Ctx { game: g, assets: a });
        if m.top_id() == Some(ScreenId::Message) {
            break;
        }
    }
    if let Ok(dir) = std::env::var("LORDS2_SHOT_DIR") {
        let mut canvas = l2_view::Canvas::screen();
        m.draw(&Ctx { game: g, assets: a }, &mut canvas);
        let mut rgba = vec![0u8; 640 * 480 * 4];
        canvas.to_rgba(&a.palette, &mut rgba);
        let mut out = b"P6 640 480 255\n".to_vec();
        out.extend(rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]));
        std::fs::write(format!("{dir}/{name}.ppm"), out).unwrap();
    }
    (m.top_id() == Some(ScreenId::Message)).then(|| g.messages.open().map_or(0, |r| r.group))
}

/// One letter of each `Msg_DrawWindow` (`0x0047309E`) arm the season uses: categories 0,
/// 3, `0x10`, `0x12`, and category 0 with `+0x13` set. Ablation: `season_letters::post`.
#[test]
fn the_window_opens_on_the_letter_when_the_season_has_turned() {
    let a = assets();

    let mut g = world();
    army(&mut g, 1, 1, 400);
    g.kingdom.realms[1].gold = 0;
    season(&mut g);
    assert_eq!(opens(&mut g, &a, "unpaid"), Some(0x10E));

    let mut g = world();
    g.kingdom.counties[2].happiness = 0;
    season(&mut g);
    assert_eq!(opens(&mut g, &a, "unrest"), Some(0x92));

    let mut g = world();
    g.kingdom.options.armies_eat = true;
    g.kingdom.counties[2].grain = 0;
    army(&mut g, 1, 2, 400);
    season(&mut g);
    assert_eq!(opens(&mut g, &a, "unfed"), Some(0x116));

    let mut g = world();
    let c = &mut g.kingdom.counties[2];
    c.castle_type = 2;
    c.castle_degraded = 1;
    c.castle_work_total = 100;
    season(&mut g);
    assert_eq!(opens(&mut g, &a, "castle"), Some(0xA3));

    let mut g = world();
    army(&mut g, 3, 10, 400);
    g.kingdom.realms[3].gold = 0;
    g.kingdom.realms[3].bankrupt_stage = 5;
    season(&mut g);
    assert_eq!(opens(&mut g, &a, "rival-mutiny"), Some(0x111));
}
