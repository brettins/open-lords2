//! C381, #557: save blocks 195 and 196, the battle music toggles `Music_StartBattle` (`0x00477B2F`) steps.

use l2_formats::save::Save;
use l2_game::audio::track::BattleCycle;
use l2_game::{save, Game};
use l2_kingdom::tables::Tables;

/// Ablation: `music::encode` writing 0 for either toggle.
#[test]
fn a_save_keeps_both_battle_music_toggles() {
    for (field, siege) in [(1, 0), (0, 1)] {
        let mut game = Game::new(5);
        game.battle_music = BattleCycle { field, siege };
        let loaded = save::decode(&save::encode(&game), Tables::DEFAULT).expect("our own bytes");
        assert_eq!(loaded.battle_music, BattleCycle { field, siege });
    }
}

/// Ablation: `music::decode` reading the section whatever the version.
#[test]
fn a_version_16_save_loads_with_the_toggles_at_start_up() {
    let mut game = Game::new(5);
    game.battle_music = BattleCycle { field: 1, siege: 1 };
    let old = crate::older_prefix::as_version(&save::encode(&game), 16, 2 + 1 + 1);
    let loaded = save::decode(&old, Tables::DEFAULT).expect("16 loads");
    assert_eq!(loaded.battle_music, BattleCycle::default());
}

/// Ablation: the `saved_music` lines in `scenario::from_save`, or its two addresses swapped.
#[test]
fn an_original_save_brings_its_toggles() {
    for (name, field, siege) in [("battle-during.sav", 1, 0), ("siege-sieging.sav", 1, 1), ("battle-before.sav", 0, 0)] {
        let saved: Save = l2_testkit::fixture!(name);
        let game = l2_game::scenario::from_save(&saved, Tables::DEFAULT).expect("loads");
        assert_eq!(game.battle_music, BattleCycle { field, siege }, "{name}");
        assert!(game.battle_music_loaded, "{name}");
    }
}
