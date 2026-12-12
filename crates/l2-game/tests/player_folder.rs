//! #187, C301: no test reaches the player's own data folder.

use l2_game::saves;
use std::path::{Path, PathBuf};

/// Ablate the `PROFILE` test in `saves::unscoped`. #274: by the variable's value, not the environment's.
#[test]
fn a_test_that_scopes_no_folder_has_none() {
    assert_eq!(saves::unscoped(None), None, "an unscoped test resolved a data folder");
    assert_eq!(saves::unscoped(Some("")), None);
    assert_eq!(saves::unscoped(Some("/named")), Some(PathBuf::from("/named")));
    if std::env::var_os(saves::DIR_VAR).is_none() {
        assert_eq!(saves::dir(), None);
        assert_eq!(l2_game::prefs::path(), None);
        assert!(l2_game::prefs::save(&l2_game::game::Prefs::default()).is_err());
        assert_eq!(l2_game::prefs::load(), l2_game::game::Prefs::default());
        assert_eq!(l2_game::game::custom_maps::user_dir(), None);
    }
    let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("player-folder-scope");
    let _scope = saves::scoped_dir(&scratch);
    assert_eq!(saves::dir(), Some(scratch));
}

fn sources(dir: &Path, out: &mut Vec<(PathBuf, String)>) {
    for e in std::fs::read_dir(dir).expect("a source folder").flatten() {
        let p = e.path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push((p.clone(), std::fs::read_to_string(&p).expect("a source file")));
        }
    }
}

fn crates() -> Vec<(PathBuf, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates/");
    let mut out = Vec::new();
    sources(root, &mut out);
    out.retain(|(p, _)| !p.ends_with("tests/player_folder.rs"));
    out
}

/// Ablate by calling `saves::use_profile()` anywhere but `main.rs`.
#[test]
fn only_the_games_main_opens_the_players_folder() {
    let call = ["use_profile", "("].concat();
    let mut sites: Vec<String> = crates()
        .iter()
        .filter(|(_, text)| text.contains(&call))
        .map(|(p, text)| format!("{} x{}", p.file_name().unwrap().to_string_lossy(), text.matches(&call).count()))
        .collect();
    sites.sort();
    assert_eq!(sites, ["main.rs x1", "saves.rs x1"], "the definition, and main's one call");
}

/// Ablate the `.env(DIR_VAR, …)` on the child in `tests/net_game/live_drop.rs`.
#[test]
fn a_test_that_runs_the_game_hands_it_a_folder() {
    let exe = ["CARGO_BIN_EXE", "_l2-game"].concat();
    for (path, text) in crates().iter().filter(|(_, t)| t.contains(&exe)) {
        let spawns = text.matches(&exe).count();
        let scoped = text.matches("saves::DIR_VAR,").count();
        assert!(scoped >= spawns, "{}: each child needs `.env(saves::DIR_VAR, <a folder of the test's>)`", path.display());
    }
}

/// #187. Ablate `set(&mut p, key, v)` in `prefs::decode`: the keys that are there are lost too.
#[test]
fn a_preferences_file_with_keys_missing_keeps_the_keys_it_has() {
    use l2_game::game::{BattleControls, Prefs};
    use l2_game::prefs::{decode, encode};
    let d = Prefs::default();
    let mine = Prefs {
        music: false,
        tip_screens: false,
        scroll_speed: 30,
        full_screen: false,
        wide: false,
        tips_once: true,
        tips_read: 0b11,
        battle_controls: BattleControls::Modern,
        ..d
    };
    let whole = encode(&mine);
    let gone = ["Music=", "Wide=", "TipsRead=", "SetupOptCrowns="];
    let cut: String =
        whole.lines().filter(|l| !gone.iter().any(|k| l.starts_with(k))).map(|l| format!("{l}\n")).collect();
    assert_ne!(cut, whole);
    let want = Prefs { music: d.music, wide: d.wide, tips_read: 0, ..mine };
    assert_eq!(decode(&cut), want, "a missing key cost a key that was there");
}

/// Moved from `prefs.rs` for its size cap. Ablate the `"FullScreen"` arm of `prefs::set`.
#[test]
fn full_screen_is_the_default_and_windowed_is_remembered() {
    use l2_game::game::Prefs;
    use l2_game::prefs::{decode, encode};
    assert!(Prefs::default().full_screen, "Display_Init 0x0042E5C0 forces g_optFullScreen = 1");
    let text = encode(&Prefs { full_screen: false, ..Prefs::default() });
    assert!(!decode(&text).full_screen, "the windowed choice came back full screen");
}
