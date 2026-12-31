//! B108, C427: the first turn after a load through the title page's load box, right after launch.
use super::*;
use crate::game::{Assets, Experience};
use crate::screen::Ctx;
use crate::{saves, Game};
use l2_kingdom::unit::UnitKind;

fn load_after_launch(assets: &Assets, name: &str, choice: Experience) -> Game {
    let tables = l2_kingdom::tables::Tables::DEFAULT;
    let mut game = crate::scenario::title_world(assets, l2_kingdom::Quirks::default(), tables).expect("the title world");
    choice.apply(&mut game.prefs);
    let mut screen = SaveLoadScreen::front_end();
    screen.set_name(name);
    screen.confirm(&mut Ctx { game: &mut game, assets });
    game
}

/// The tiles each merchant goes in the next turn, and the turn's ticks.
fn play_a_turn(game: &mut Game) -> (Vec<u8>, u32) {
    let merchants = |g: &Game| -> Vec<(u8, u8)> {
        g.kingdom.campaign.units.iter().filter(|(_, u)| u.kind == UnitKind::Merchant).map(|(_, u)| u.tile()).collect()
    };
    let before = merchants(game);
    assert_eq!(before.len(), 6, "the save was not loaded");
    let ticks = crate::turn::end_turn(game).expect("the turn comes round").ticks;
    let far = before.iter().zip(merchants(game)).map(|(a, b)| a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))).collect();
    (far, ticks as u32)
}

/// The save is written with every switch at the original's, as one made before C427 is. Ablation: `kept` true, or read
/// from the loaded game's own quirks, in `SaveLoadScreen::confirm`.
#[test]
fn merchants_walk_their_routes_on_the_first_turn_after_a_load_when_fixed() {
    let Some(dir) = l2_testkit::install_dir() else { l2_testkit::skip!("no game install") };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("the install mounts");
    let assets = Assets::load(&platform.vfs).expect("assets load");
    let saved = crate::scenario::from_save(&l2_testkit::england!(), l2_kingdom::tables::Tables::DEFAULT).expect("loads");
    let scratch = std::env::temp_dir().join(format!("l2-firstturn-{}", std::process::id()));
    let _scope = saves::scoped_dir(&scratch);
    saves::write("fresh", &saved).expect("write a save");
    let mut classic = load_after_launch(&assets, "fresh", Experience::Classic);
    let mut enhanced = load_after_launch(&assets, "fresh", Experience::Enhanced);
    assert!(classic.kingdom.options.quirks.reproduces(l2_net::Quirk::LoadKeepsLastMoveCosts));
    assert!(enhanced.kingdom.options.quirks.is_fixed(l2_net::Quirk::LoadKeepsLastMoveCosts), "the bugs page's row");
    let (near, short) = play_a_turn(&mut classic);
    let (far, long) = play_a_turn(&mut enhanced);
    eprintln!("Classic {near:?} in {short} ticks, Enhanced {far:?} in {long}");
    // `Unit_Step` (`0x00465D28`) walks an empty path's (0, 0) for one tile.
    assert!(near.iter().all(|&t| t <= 1), "{near:?}");
    assert!(far.iter().all(|&t| t > 1), "{far:?}");
    assert!(long > short);
    let _ = std::fs::remove_dir_all(&scratch);
}
