//! #47: the community `.l2map` files in `$LORDS2_FIXTURES/l2map`, as slots 60.. of a real install.

use super::*;
use l2_game::game::custom_maps::{self, FIRST_CUSTOM_SLOT};

fn with_custom_maps() -> Option<(Assets, usize)> {
    let dir = l2_testkit::fixtures_dir()?.join("l2map");
    let files = custom_maps::read_dir(&dir);
    let mut ids: Vec<u64> = files.iter().map(|(_, b)| l2_net::hash::xxhash64(b, 0)).collect();
    ids.sort();
    ids.dedup();
    if files.is_empty() {
        return None;
    }
    let platform = l2_mods::Platform::builder().base(install()?).build().ok()?;
    let mut assets = Assets::load(&platform.vfs).ok()?;
    let refused = assets.add_custom_maps(files);
    assert!(refused.is_empty(), "{refused:?}");
    Some((assets, ids.len()))
}

#[test]
fn every_custom_map_starts_a_game_with_its_own_names_and_minimap() {
    let Some((assets, distinct)) = with_custom_maps() else {
        l2_testkit::skip!("no install, or no $LORDS2_FIXTURES/l2map");
    };
    let maps = assets.custom_maps();
    assert_eq!(maps.len(), distinct);
    let listed = assets.scenario_slots();
    let base = l2_game::setup::SetupOptions::new().commit(1, l2_kingdom::Quirks::default());
    let settings = l2_game::setup::Settings { ai_lords: 1, ..base };
    let tables = Game::new(scenario::SEED).kingdom.tables;
    for (i, m) in maps.iter().enumerate() {
        assert_eq!(m.slot, FIRST_CUSTOM_SLOT + i);
        assert!(listed.contains(&m.slot), "{}: not in the setup list", m.file);
        let game = scenario::new_game(&assets, m.slot, &settings, 1, 1, scenario::SEED, tables)
            .unwrap_or_else(|e| panic!("{}: {e}", m.file));
        assert_eq!(game.custom_map.as_ref().map(|r| r.id), Some(m.id));
        assert_eq!(assets.shell.text(l2_game::shell::MAP_NAME_GROUP, m.slot), m.name, "{}: group 101", m.file);
        assert!(!assets.shell.text(100, m.slot * 20 + 1).is_empty(), "{}: county 1's name", m.file);
        let minimap = assets.minimap(m.slot).expect("a custom map's minimap");
        let on_map = (1..=game.kingdom.county_count as u8).filter(|c| minimap.counties.contains(c));
        assert_eq!(on_map.count(), game.kingdom.county_count, "{}: minimap counties", m.file);
    }
}

#[test]
fn venice_reads_its_county_names_from_the_file() {
    let Some((assets, _)) = with_custom_maps() else {
        l2_testkit::skip!("no install, or no $LORDS2_FIXTURES/l2map");
    };
    let venice = assets.custom_maps().iter().find(|m| m.name == "Venice").expect("Venice");
    let s = venice.slot;
    assert_eq!(assets.shell.text(100, s * 20), "Laguna");
    assert_eq!(assets.shell.text(100, s * 20 + 1), "Murano");
    assert_eq!(assets.shell.text(100, s * 20 + 8), "Cannaregio");
}
