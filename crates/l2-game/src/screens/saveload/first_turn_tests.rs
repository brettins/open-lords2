//! B108, C427: the first turn after a load through the title page's load box, right after launch.
use super::*;
use crate::game::Assets;
use crate::screen::Ctx;
use crate::{saves, Game};
use l2_kingdom::unit::UnitKind;

fn load_after_launch(assets: &Assets, name: &str, fixes: l2_kingdom::Quirks) -> Game {
    let tables = l2_kingdom::tables::Tables::DEFAULT;
    let mut game = crate::scenario::title_world(assets, l2_kingdom::Quirks::default(), tables).expect("the title world");
    game.prefs.fixes = fixes;
    let mut screen = SaveLoadScreen::front_end();
    screen.set_name(name);
    screen.confirm(&mut Ctx { game: &mut game, assets });
    game
}

fn merchants(g: &Game) -> Vec<(u8, u8)> {
    g.kingdom.campaign.units.iter().filter(|(_, u)| u.kind == UnitKind::Merchant).map(|(_, u)| u.tile()).collect()
}

/// The tiles each merchant goes in the next turn, and the turn's ticks.
fn play_a_turn(game: &mut Game) -> (Vec<u8>, u32) {
    let before = merchants(game);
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
    let mut kept = load_after_launch(&assets, "fresh", l2_kingdom::Quirks::FAITHFUL);
    let mut fixed = load_after_launch(&assets, "fresh", l2_kingdom::Quirks::PLAIN);
    for g in [&kept, &fixed] {
        assert_eq!(merchants(g), merchants(&saved), "the save was not loaded");
    }
    let (near, short) = play_a_turn(&mut kept);
    let (far, long) = play_a_turn(&mut fixed);
    eprintln!("Kept {near:?} in {short} ticks, fixed {far:?} in {long}");
    // `Unit_Step` (`0x00465D28`) walks an empty path's (0, 0) for one tile.
    assert!(near.iter().all(|&t| t <= 1), "{near:?}");
    assert!(far.iter().all(|&t| t > 1), "{far:?}");
    assert!(long > short);
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Only a load reads B108, so its row on the bugs page is the player's own even in a game that holds other fixes.
/// Ablation: `LOAD_READS` in `set_quirk` or `quirk_reproduced`.
#[test]
fn the_row_ticked_in_a_game_with_other_fixes_reaches_the_next_load() {
    use crate::screens::options::{quirk_reproduced, quirk_rows, set_quirk};
    use l2_net::Quirk;
    let mut game = Game::new(1);
    game.prefs.fixes = l2_kingdom::Quirks::FAITHFUL;
    game.kingdom.options.quirks = game.prefs.fixes;
    game.kingdom.options.quirks.set_reproduced(Quirk::EmpireTaxHappinessWraps, false);
    for q in [Quirk::LoadKeepsLastMoveCosts, Quirk::FullHealthBandsGood] {
        let row = quirk_rows().into_iter().find(|r| r.entry == q.entry()).expect("a row");
        assert!(quirk_reproduced(row, &game));
        set_quirk(row, false, &mut game);
        assert!(!quirk_reproduced(row, &game));
    }
    assert!(game.prefs.fixes.is_fixed(Quirk::LoadKeepsLastMoveCosts));
    assert!(game.prefs.fixes.reproduces(Quirk::FullHealthBandsGood), "the save's own rule");
    game.kingdom.options.quirks = l2_kingdom::Quirks::FAITHFUL;
    let row = quirk_rows().into_iter().find(|r| r.entry == "B108").expect("a row");
    assert!(!quirk_reproduced(row, &game), "a save from before C427");
}

/// A save from before C427 differs from its player's own set in B108 alone. Ablation: the `held.set_reproduced` line in `set_quirk`.
#[test]
fn an_older_save_still_passes_a_tick_on_to_the_players_own_set() {
    use crate::screens::options::{quirk_rows, set_quirk};
    use l2_net::Quirk;
    let mut game = Game::new(1);
    game.prefs.fixes = l2_kingdom::Quirks::PLAIN;
    game.kingdom.options.quirks = game.prefs.fixes;
    game.kingdom.options.quirks.set_reproduced(Quirk::LoadKeepsLastMoveCosts, true);
    let row = quirk_rows().into_iter().find(|r| r.entry == Quirk::HarvestIgnoresLabourCap.entry()).expect("a row");
    set_quirk(row, false, &mut game);
    assert!(game.prefs.fixes.is_fixed(Quirk::HarvestIgnoresLabourCap));
}
