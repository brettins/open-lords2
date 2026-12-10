use super::*;

fn flipped() -> Prefs {
    Prefs {
        tip_screens: false,
        tool_tips: false,
        music: false,
        scroll_speed: 30,
        game_speed: 40,
        debug_overlay: true,
        full_screen: false,
        sharp_text: true,
        wide: false,
        battle_zoomed_out: true,
        battle_controls: crate::game::BattleControls::Modern,
        wasd_pan: false,
        keep_pointer: crate::pointer_grab::KeepPointer::Always,
        style_chosen: true,
        style_upgrade: true,
        battle_fixes: true,
        modern_tip_seen: true,
        kept: Kept {
            player_name: PlayerName::new("Ed; the Bold"),
            setup: {
                let mut s = SetupOptions::new();
                for (n, (_, i)) in SETUP_KEYS.iter().enumerate() {
                    s.set(*i, n % 2);
                }
                s
            },
            letters: [None, Some(letter("Thou art; a knave")), None, Some(letter("x"))],
            campaign_map: 8,
            campaign_track: crate::victory::Track::Second,
        },
        install: crate::net::InstallId([0xA5; 16]),
        ..Prefs::default()
    }
}

/// The shipped `lords2.inf`, 0x468 bytes, is the layout `Kept` cites.
#[test]
fn the_shipped_block_holds_the_fields_where_kept_says() {
    let Some(dir) = l2_testkit::install_dir() else { l2_testkit::skip!("no game install") };
    let Ok(b) = std::fs::read(dir.join("lords2.inf")) else { l2_testkit::skip!("no lords2.inf") };
    assert_eq!(b.len(), 0x468, "Options_Save's __write length");
    let dword = |o: usize| i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    assert_eq!(dword(0x24), MAGIC, "g_optionsMagic at +0x24");
    for (n, (key, _)) in SETUP_KEYS.iter().enumerate() {
        let at = 0xA8 + 4 * n;
        assert!((0..=6).contains(&dword(at)), "{key} at +{at:#X} is a drop-down index");
    }
    let name = PlayerName::from_bytes(b[..crate::text::PLAYER_NAME_LEN].try_into().unwrap());
    assert!(!name.is_empty(), "the player name at +0x00");
    assert!(b[0xD8..0xD8 + 0x320].iter().any(|c| *c >= 0x20), "the letters at +0xD8");
}

#[test]
fn every_field_we_carry_survives_the_round_trip() {
    let p = flipped();
    assert_eq!(decode(&encode(&p)), p);
    let keys = KEYS.iter().map(|(k, _)| *k).chain(SETUP_KEYS.iter().map(|(k, _)| *k));
    let kept = ["PlayerName", "LetterDraft2", "LetterDraft4", "CampaignMap", "CampaignTrack", "InstallId"];
for key in keys.chain(kept) {
        assert!(encode(&p).contains(&format!("\n{key}=")), "{key} is not written");
    }
    assert!(!encode(&p).contains("LetterDraft1="), "an untouched draft stays L2.eng's");
}

/// Ablate the `CONTROLS_KEY` arm in `decode`: Modern comes back Classic.
#[test]
fn battle_controls_default_to_classic_and_survive_the_file() {
    assert_eq!(Prefs::default().battle_controls, crate::game::BattleControls::Classic);
    assert!(encode(&Prefs::default()).contains("\nBattleControls=Classic"));
    let modern = Prefs { battle_controls: crate::game::BattleControls::Modern, ..Prefs::default() };
    assert_eq!(decode(&encode(&modern)).battle_controls, crate::game::BattleControls::Modern);
    let junk = encode(&modern).replace("BattleControls=Modern", "BattleControls=Telepathy");
    assert_eq!(decode(&junk).battle_controls, crate::game::BattleControls::Classic, "unknown: the default");
}

#[test]
fn the_tutorial_toggle_comes_back_off() {
    let text = encode(&Prefs { tip_screens: false, ..Prefs::default() });
    assert!(!decode(&text).tip_screens, "the flag the player turned off came back on");
    assert!(Prefs::default().tip_screens, "Options_SetDefaults 004a0000.c:6090 sets it");
}

/// `Options_Validate` (`0x004AE2BD`) re-defaults the whole block when
/// `g_optionsMagic` is not `0x7EC`.
#[test]
fn a_file_without_the_magic_is_discarded_whole() {
    let good = encode(&flipped());
    assert_eq!(decode(&good.replace(&format!("Magic={MAGIC}"), "Magic=1")), Prefs::default());
    assert_eq!(decode(&good.replace(&format!("Magic={MAGIC}\n"), "")), Prefs::default());
    assert_eq!(decode(""), Prefs::default());
    assert_eq!(decode("[Options]\nMagic=2028\nTipScreens=junk\n"), Prefs::default());
}

#[test]
fn a_hand_edited_speed_is_clamped_to_the_spinners_range() {
    let text = format!("[{SECTION}]\nMagic={MAGIC}\nScrollSpeed=9999\nGameSpeed=-5\n");
    assert_eq!(decode(&text).scroll_speed, Prefs::SPEED_MAX);
    assert_eq!(decode(&text).game_speed, Prefs::SPEED_MIN);
}

#[test]
fn the_file_lands_beside_our_saves_and_never_inside_an_install() {
    let dir = std::env::temp_dir().join(format!("l2-prefs-{}", std::process::id()));
    let _scope = crate::saves::scoped_dir(&dir);
    let written = save(&flipped()).expect("write the preferences file");
    assert_eq!(written, dir.join(FILE));
    assert_eq!(load(), flipped());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(load(), Prefs::default(), "a missing file leaves the defaults");
}

/// #67. Ablate `saves::replace` in `write` for `std::fs::write`: the new block lands.
#[test]
fn a_write_that_fails_leaves_the_previous_file_whole() {
    let dir = std::env::temp_dir().join(format!("l2-prefs-torn-{}", std::process::id()));
    let _scope = crate::saves::scoped_dir(&dir);
    save(&flipped()).unwrap();
    std::fs::create_dir_all(dir.join(format!("{FILE}.part"))).unwrap();
    assert!(save(&Prefs::default()).is_err(), "the blocked temp file let the write through");
    assert_eq!(load(), flipped(), "a failed write disturbed prefs.ini");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn full_screen_is_the_default_and_windowed_is_remembered() {
    assert!(Prefs::default().full_screen, "Display_Init 0x0042E5C0 forces g_optFullScreen = 1");
    let text = encode(&Prefs { full_screen: false, ..Prefs::default() });
    assert!(!decode(&text).full_screen, "the windowed choice came back full screen");
}

#[test]
fn the_install_path_survives_a_settings_save() {
    let dir = std::env::temp_dir().join(format!("l2-prefs-install-{}", std::process::id()));
    let _scope = crate::saves::scoped_dir(&dir);
    let game = PathBuf::from(r"D:\Play\Lords; II");
    remember_install(&Prefs::default(), &game).unwrap();
    assert_eq!(remembered_install(), Some(game.clone()));
    save(&flipped()).unwrap();
    assert_eq!(remembered_install(), Some(game), "save dropped the remembered install");
    assert_eq!(load(), flipped(), "the install line disturbed the settings");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The shipped `L2.INI`, which is `Ini_ReadConfig`'s input and not a
/// preferences file: if it ever grew a player-facing key, this fails.
#[test]
fn the_installs_l2_ini_holds_only_the_two_hardware_keys() {
    let Some(dir) = l2_testkit::install_dir() else { l2_testkit::skip!("no game install") };
    let Ok(text) = std::fs::read_to_string(dir.join("L2.INI")) else {
        l2_testkit::skip!("no L2.INI in the install")
    };
    let keys: Vec<String> = text
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, _)| k.trim().to_string())
        .collect();
    assert_eq!(keys, ["CDDrive", "WindowsDir"], "L2.INI in {}", dir.display());
    assert!(text.contains("[Config]"), "the one section header, which no reader parses");
    for absent in ["TipScreens", "ToolTips", "Music", "Speech", "Animations"] {
        assert!(!text.contains(absent), "{absent} is in lords2.inf, not L2.INI");
    }
}

/// #133. Ablation: drop `!text.contains("StyleChosen=")` and a file this build wrote reads as an upgrade.
#[test]
fn only_a_file_from_before_the_style_question_counts_as_an_upgrade() {
    let now = encode(&Prefs::default());
    assert!(!predates(&now), "this build writes StyleChosen=0");
    let old: String = now.lines().filter(|l| !l.starts_with("StyleChosen=")).map(|l| format!("{l}\n")).collect();
    assert!(predates(&old));
    assert!(!predates(""), "no file is a new install");
    assert!(decode(&encode(&Prefs { style_chosen: true, ..Prefs::default() })).style_chosen);
}
