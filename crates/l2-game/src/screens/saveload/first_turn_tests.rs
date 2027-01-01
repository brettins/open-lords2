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

/// C464: whatever a save was written under, its game and the next one play by the player's own fixes, and the bugs page and
/// the Classic or Enhanced box agree. Ablation: `take_the_players_fixes` out of `SaveLoadScreen::confirm`; the `prefs` line of `set_quirk`.
#[test]
fn a_loaded_game_plays_by_the_players_own_fixes() {
    use crate::game::{Experience, Quirks};
    use crate::screens::options::{quirk_choice, quirk_rows, quirk_ticked, set_quirk_choice};
    let scratch = std::env::temp_dir().join(format!("l2-ownfixes-{}", std::process::id()));
    let _scope = saves::scoped_dir(&scratch);
    let assets = Assets::placeholder();
    let load = |game: &mut Game, name: &str| {
        let mut screen = SaveLoadScreen::new(Mode::Load);
        screen.set_name(name);
        screen.confirm(&mut Ctx { game, assets: &assets });
        assert_eq!(game.kingdom.turn_count, 7, "{name} was not loaded");
    };
    let mut saved = Game::new(1);
    saved.kingdom.turn_count = 7;
    for (name, rules) in [("kept", l2_kingdom::Quirks::FAITHFUL), ("all", l2_kingdom::Quirks::FIXED)] {
        saved.kingdom.options.quirks = rules;
        saves::write(name, &saved).expect("write a save");
    }
    for card in Experience::ALL {
        for name in ["kept", "all"] {
            let mut game = Game::new(1);
            card.apply(&mut game.prefs);
            let own = game.prefs;
            load(&mut game, name);
            assert_eq!(game.prefs, own, "a load changed the player's choice");
            assert_eq!((game.kingdom.options.quirks, game.presentation_quirks), (own.fixes, own.screen_fixes), "{card:?} {name}");
            assert!(quirk_rows().into_iter().all(|r| quirk_ticked(r, &game) == (own_has(&own, r))), "the page says otherwise");

            set_quirk_choice(1, &mut game);
            assert_eq!((game.prefs.fixes, game.prefs.screen_fixes), (l2_kingdom::Quirks::FAITHFUL, Quirks::default()));
            assert_eq!(quirk_choice(&game), Some(1));
            set_quirk_choice(0, &mut game);
            assert_eq!(Experience::of(&game.prefs), Some(card), "its rule changes came back");
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

fn own_has(p: &crate::game::Prefs, row: crate::screens::options::QuirkRow) -> bool {
    match row.home {
        crate::screens::options::Home::Behavioural(q) => p.fixes.is_fixed(q),
        crate::screens::options::Home::Presentation(f) => p.screen_fixes.is_fixed(f),
    }
}

/// B99 fixed: a save written before the player's phase gives the turn its whole limit, by the player's fixes and not the save's.
/// Ablation: `restart_after_load` out of `take_the_players_fixes`.
#[test]
fn the_turn_clock_restarts_by_the_players_fixes() {
    let at = |own: l2_kingdom::Quirks, saves: l2_kingdom::Quirks| {
        let mut game = Game::new(1);
        game.kingdom.options.quirks = saves;
        game.prefs.fixes = own;
        game.kingdom.turn.phase = l2_kingdom::phase::Phase::SeasonEnd;
        crate::save::take_the_players_fixes(&mut game);
        game.turn_clock.restarts_after_load()
    };
    let (kept, fixed) = (l2_kingdom::Quirks::FAITHFUL, l2_kingdom::Quirks::PLAIN);
    assert_eq!((at(fixed, kept), at(kept, fixed)), (true, false));
}
