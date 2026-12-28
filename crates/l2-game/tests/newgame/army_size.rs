#![allow(unused_imports)]
use super::*;
use super::start_game::*;
use super::campaign::*;
use super::heraldry::*;
use std::path::PathBuf;
use l2_formats::maps::MapSet;
use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::scenario;
use l2_game::screen::{Ctx, Screen, ScreenId, Transition};
use l2_game::screens::setup::{
    SetupPage, SetupScreen, CUSTOM_BUTTONS, CUSTOM_BUTTON_Y, MAP_LIST_ROW, MAP_LIST_ROWS,
    MAP_LIST_X, MAP_LIST_Y,
};
use l2_game::{turn, Game};
use l2_kingdom::realm::MAX_REALMS;

/// **The *Army Size* option raises a garrison** — `FUN_0049BD99`'s
/// `g_startArmySize` arm (`0x0049BF9E`), rows 0 and 3 of `g_startTroops`
/// (`0x004DC110`) on England.
#[test]
fn army_size_raises_the_starting_garrison() {
    let assets = assets!();
    for (row, men, troops) in [(0usize, 0, [0; 7]), (3usize, 300, [0, 0, 0, 100, 100, 100, 0])] {
        let base = l2_game::setup::SetupOptions::new().commit(1, l2_kingdom::Quirks::default());
        let settings = l2_game::setup::Settings {
            ai_lords: 1,
            garrison: l2_game::setup::START_TROOPS[row],
            ..base
        };
        let tables = Game::new(scenario::SEED).kingdom.tables;
        let mut game = scenario::new_game(&assets, ENGLAND, &settings, 1, 1, scenario::SEED, tables)
            .expect("England builds");
        settings.apply_to(&mut game);

        let armies: Vec<usize> = game
            .kingdom
            .campaign
            .units
            .iter()
            .filter(|(_, u)| u.kind == l2_kingdom::unit::UnitKind::Army)
            .map(|(id, _)| id)
            .collect();
        let want = if row == 0 { 0 } else { 2 };
        assert_eq!(armies.len(), want, "row {row}: one garrison per realm in play");

        for id in armies {
            let u = game.kingdom.campaign.units.get(id).expect("the slot is live").clone();
            assert_eq!(u.men, men, "row {row}: men");
            assert_eq!(u.troops, troops, "row {row}: the troop mix is the table row");
            let county = u.county as usize;
            assert_eq!(
                game.kingdom.counties[county].owner, u.owner,
                "row {row}: the garrison stands in its own realm's county",
            );
            assert_eq!(u.home_county, u.county, "row {row}: home county");
            let f = game.kingdom.campaign.map.flags_at(u.x, u.y);
            let bare = !(l2_kingdom::map::flags::ROAD | l2_kingdom::map::flags::BOUNDARY);
            assert_eq!(f & bare, 0, "row {row}: the muster tile is bare");
            assert_eq!(game.kingdom.counties[county].levy_surcharge, 0, "row {row}: surcharge");
        }

        for c in game.kingdom.county_ids() {
            assert_eq!(
                game.kingdom.counties[c].population, settings.county.population,
                "row {row}: county {c} kept its people",
            );
        }
        for id in 1..MAX_REALMS {
            if game.kingdom.realms[id].in_play {
                assert_eq!(game.kingdom.realms[id].weapons, settings.armoury, "row {row}: armoury");
            }
        }
    }
}


/// `Game_SetupRealmsAndCounties` (`0x0049BD99`) calls `Army_Create` before it writes any `+0x297`, so the garrison's
/// labour rounds see no industry on. `[V]` Ablation: `with_industries_off` round `create_army` in `apply_to`.
#[test]
fn a_starting_garrison_leaves_the_industries_as_a_start_without_one() {
    let assets = assets!();
    let industries = |row: usize| {
        let base = l2_game::setup::SetupOptions::new().commit(1, l2_kingdom::Quirks::default());
        let settings = l2_game::setup::Settings { ai_lords: 3, garrison: l2_game::setup::START_TROOPS[row], ..base };
        let tables = Game::new(scenario::SEED).kingdom.tables;
        let mut game = scenario::new_game(&assets, ENGLAND, &settings, 1, 1, scenario::SEED, tables)
            .expect("England builds");
        settings.apply_to(&mut game);
        game.kingdom.county_ids().map(|c| game.kingdom.counties[c].industry).collect::<Vec<_>>()
    };
    let without = industries(0);
    assert!(without.iter().flatten().any(|i| i.enabled), "a start county has an industry on");
    for row in 1..l2_game::setup::START_TROOPS.len() {
        assert_eq!(industries(row), without, "row {row}");
    }
}

/// `Game_SetupRealmsAndCounties` (`0x0049BD99`): each `Army_Create`'s recount prices every county on its opening herd,
/// and an unowned county's hundred sacks come after the last one (`00490000.c:5590-5597`). `[V]`
/// Red when ablated: `recount_troops` in `create_army`, or the hundred sacks moved back above the garrisons.
#[test]
fn a_starting_garrison_prices_the_unowned_counties_on_their_opening_herd() {
    let assets = assets!();
    let base = l2_game::setup::SetupOptions::new().commit(1, l2_kingdom::Quirks::default());
    let settings = l2_game::setup::Settings { ai_lords: 3, garrison: l2_game::setup::START_TROOPS[1], ..base };
    let tables = Game::new(scenario::SEED).kingdom.tables;
    let mut game =
        scenario::new_game(&assets, ENGLAND, &settings, 1, 1, scenario::SEED, tables).expect("England builds");
    settings.apply_to(&mut game);
    let unowned: Vec<_> = game.kingdom.county_ids().filter(|&c| game.kingdom.counties[c].owner == 0).collect();
    assert!(!unowned.is_empty());
    for c in unowned {
        let c = &game.kingdom.counties[c];
        assert_eq!((c.herd_available, c.grain_available), (settings.county.herd, settings.county.grain));
        assert_eq!(c.grain, settings.county.grain + l2_game::setup::UNOWNED_COUNTY_GRAIN_BONUS);
    }
}

/// `Game_SetupRealmsAndCounties` (`0x0049BD99`) adds the garrison's wages to its realm's gold (`00490000.c:5706`), and
/// `Wages_ForUnit` (`0x004AD52B`) reads `g_optDifficulty`. #462 `[V]` Red when ablated: `difficulty` in `create_army`.
#[test]
fn a_starting_garrison_adds_its_wages_at_the_games_difficulty_to_the_gold() {
    let assets = assets!();
    for (difficulty, ai_wages) in [100, 60, 30, 30].into_iter().enumerate() {
        let mut options = l2_game::setup::SetupOptions::new();
        options.set(l2_game::setup::option::DIFFICULTY, difficulty);
        options.set(l2_game::setup::option::ARMY_SIZE, 3);
        let settings = options.commit(1, l2_kingdom::Quirks::default());
        let tables = Game::new(scenario::SEED).kingdom.tables;
        let mut game =
            scenario::new_game(&assets, ENGLAND, &settings, 1, 1, scenario::SEED, tables).expect("England builds");
        settings.apply_to(&mut game);
        for r in game.kingdom.realms[1..].iter().filter(|r| r.in_play) {
            let wages = if r.is_human { 75 } else { ai_wages };
            assert_eq!((r.wages, r.gold), (wages, settings.gold + wages), "difficulty {difficulty}");
        }
    }
}
