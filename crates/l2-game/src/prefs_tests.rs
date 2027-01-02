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
        keep_pointer: false,
        look_for_updates: false,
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

/// C444. Ablation: `experience_asked: true` at the top of `decode` and v0.3.0's file is not asked.
#[test]
fn an_install_from_before_the_question_is_asked_once() {
    assert!(!Prefs::default().experience_asked, "no prefs.ini");
    let old = encode(&Prefs::default()).lines().filter(|l| !l.starts_with("ExperienceAsked")).collect::<Vec<_>>().join("\n");
    assert!(!decode(&old).experience_asked, "a file from before the question");
    assert!(!decode(&encode(&Prefs::default())).experience_asked, "written, quit unanswered");
    let answered = Prefs { experience_asked: true, ..Prefs::default() };
    assert!(decode(&encode(&answered)).experience_asked);
}

/// #404. Ablation: write the card as `Enhanced` always, or skip `carry_forward` in `decode`.
#[test]
fn a_card_chosen_before_a_fix_joined_it_is_the_card_after_a_reload() {
    use crate::game::Experience;
    let mut p = Prefs::default();
    Experience::Enhanced.apply(&mut p);
    let mut thumbs = Prefs { fixes: l2_net::Quirks::FAITHFUL, screen_fixes: crate::game::Quirks::default(), ..Prefs::default() };
    thumbs.screen_fixes.set_fixed("thumbs_down_closes_split_prompt", true);
    let before_b94 = encode(&p).replace(&format!(",{}", crate::game::fixes::ids(&thumbs)), "");
    assert_ne!(before_b94, encode(&p));
    assert!(before_b94.contains("Experience=Enhanced"));
    assert_eq!(Experience::of(&decode(&before_b94)), Some(Experience::Enhanced));
    Experience::Enhanced.apply(&mut p);
    p.fixes.set_reproduced(l2_net::Quirk::DeadHumanCanStillWin, true);
    let by_hand = encode(&p);
    assert!(by_hand.contains("Experience=Custom"));
    assert_eq!(decode(&by_hand), p);
}

/// C444. Ablation: drop `fix_plain` or the `KeptBugs` arm in `decode`, or its line in `encode`.
#[test]
fn a_file_from_before_gets_the_plain_fixes_and_every_original_bug_stays_chosen() {
    use crate::game::{fixes::ids, Quirks};
    let old = format!("[{SECTION}]\nMagic={MAGIC}\nWide=1\nBattleControls=Modern\n");
    let p = decode(&old);
    assert_eq!((p.fixes, p.screen_fixes), (l2_net::Quirks::PLAIN, Quirks::plain()));
    let classic = decode(&format!("{old}Fixes=\nExperience=Classic\nFixesFrom=Custom\n"));
    assert_eq!((classic.fixes, classic.screen_fixes), (p.fixes, p.screen_fixes));
    let every_bug = Prefs { fixes: l2_net::Quirks::FAITHFUL, screen_fixes: Quirks::default(), ..p };
    let back = decode(&encode(&every_bug));
    assert_eq!(ids(&back), "");
    assert_eq!(back, every_bug);
}

/// C464: every rule change of the older page ticked, written before B349. Ablation: drop `join_newer` or the `LeftOff` arm in `decode`,
/// or its line in `encode`.
#[test]
fn a_custom_file_gets_a_rule_change_it_never_saw_and_keeps_one_switched_off() {
    use crate::game::fixes::{ids, left_off};
    let old = format!(
        "[{SECTION}]\nMagic={MAGIC}\nBattleControls=Modern\nFixes=B1,B2,B3,B4,B10,B15,B17,B42,B109,B279,B309,B276,B280,B300\n\
         Experience=Custom\nFixesFrom=Custom\n"
    );
    let mut p = decode(&old);
    assert!(ids(&p).split(',').any(|id| id == "B349"));
    assert_eq!(left_off(&p), "B14,B8");
    p.screen_fixes.set_fixed("army_panel_says_when_food_is_short", false);
    assert_eq!(decode(&encode(&p)), p, "switched off by hand");
}

/// C464: what a file holds after an update that added one Enhanced rule change (B42 here) and one plain fix (B64 here).
/// Ablation: `join_newer` or `fix_plain` dropped from `decode`; `is_newer` always true in `join_newer` turns B2 back on.
#[test]
fn an_update_turns_its_new_fixes_on_and_keeps_every_other_choice() {
    use crate::game::{fixes, Experience};
    let before_the_update = |p: &Prefs| {
        let now = encode(p);
        let old = now.replace("B42,", "").replace("B64,", "");
        assert_ne!(old, now);
        assert!(fixes::left_off(p).split(',').chain(fixes::kept(p).split(',')).all(|id| id != "B42" && id != "B64"));
        old
    };
    let mut enhanced = Prefs::default();
    Experience::Enhanced.apply(&mut enhanced);
    assert_eq!(decode(&before_the_update(&enhanced)), enhanced);

    let narrow = Prefs { wide: false, ..enhanced };
    assert_eq!(Experience::of(&narrow), None, "the page reads Custom");
    assert_eq!(decode(&before_the_update(&narrow)), narrow);
    let unmarked = before_the_update(&narrow).replace("FixesFrom=Enhanced", "");
    assert_eq!(decode(&unmarked), narrow, "a file from before `FixesFrom=`");

    let mut changed = Prefs { battle_zoomed_out: false, ..enhanced };
    changed.fixes.set_reproduced(l2_net::Quirk::EventDeckParityLocksOutEvenCounties, true);
    changed.fixes.set_reproduced(l2_net::Quirk::AiUnrestDeadBand, false);
    changed.screen_fixes.set_fixed("escape_closes_what_is_open", false);
    assert_eq!(Experience::of(&changed), None);
    assert_eq!(decode(&before_the_update(&changed)), changed);
}

/// C464: *Keep every original bug* outlives a restart without losing the rule changes it set aside, and an update's joins them.
/// Ablation: the `SET_ASIDE_KEY` line in `encode` or its arm in `decode`; `join_newer(&mut aside, ..)`.
#[test]
fn the_rule_changes_set_aside_are_kept_between_runs() {
    use crate::screens::options::set_quirk_choice;
    let mut game = crate::Game::new(1);
    crate::game::Experience::Enhanced.apply(&mut game.prefs);
    crate::screens::options::quirks_follow_prefs(&mut game);
    set_quirk_choice(1, &mut game);
    assert_eq!(crate::game::fixes::ids(&game.prefs), "");
    let text = encode(&game.prefs);
    assert_eq!(text.matches(",B42,").count(), 2, "set aside, and left off");
    for file in [text.clone(), text.replace("B42,", "")] {
        game.prefs = decode(&file);
        set_quirk_choice(0, &mut game);
        assert_eq!(crate::game::Experience::of(&Prefs { fixes: game.prefs.fixes, ..enhanced() }), Some(crate::game::Experience::Enhanced));
    }
}

fn enhanced() -> Prefs {
    let mut p = Prefs::default();
    crate::game::Experience::Enhanced.apply(&mut p);
    p
}

/// #437. Ablation: write `FixesFrom=` off `Experience::of` in `encode`, or drop its arm in `decode`.
#[test]
fn enhanced_with_a_view_row_changed_still_gets_a_fix_that_joined_later() {
    use crate::game::{fixes_are_enhanced, Experience};
    let mut p = Prefs::default();
    Experience::Enhanced.apply(&mut p);
    p.battle_zoomed_out = false;
    let saved = encode(&p);
    assert!(saved.contains("\nExperience=Custom") && saved.contains("\nFixesFrom=Enhanced"));
    let shorter = saved.replace("B2,B3,", "B2,");
    assert_ne!(shorter, saved);
    assert_eq!(decode(&shorter), p);
    p.fixes.set_reproduced(l2_net::Quirk::SplitShortfallGoesUneaten, true);
    assert!(!fixes_are_enhanced(&p));
    assert!(encode(&p).contains("\nFixesFrom=Custom"));
    assert_eq!(decode(&encode(&p)).fixes, p.fixes, "switched off by hand");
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

/// `Options_Validate` (`0x004AE2BD`) re-defaults the whole block when
/// `g_optionsMagic` is not `0x7EC`.
#[test]
fn a_file_without_the_magic_is_discarded_whole() {
    let good = encode(&flipped());
    assert_eq!(decode(&good.replace(&format!("Magic={MAGIC}"), "Magic=1")), Prefs::default());
    assert_eq!(decode(&good.replace(&format!("Magic={MAGIC}\n"), "")), Prefs::default());
    assert_eq!(decode(""), Prefs::default());
    // C444: a file from before the question is asked, so it differs from the defaults in the save list, the castle click, the held boxes, the season's scroll, the way out and the menus' size (C469) alone. Ablation: the `!save_list` block in `decode`.
    let kept = Prefs { save_list: true, castle_opens: true, boxes_hold: true, season_scroll: true, exit_to_menu: true, small_menus: None, ..Prefs::default() };
    let old = "[Options]\nMagic=2028\nTipScreens=junk\n";
    assert_eq!(decode(old), kept);
    assert!(!decode(&format!("{old}Experience=Classic\n")).save_list, "Classic keeps the 1996 box");
    assert!(!decode(&format!("{old}SaveList=0\n")).save_list);
    // C454. Ablation: the `!castle_opens` block in `decode`.
    assert!(!decode(&format!("{old}Experience=Classic\n")).castle_opens, "Classic keeps the switch");
    assert!(!decode(&format!("{old}CastleOpens=0\n")).castle_opens);
    // C465. Ablation: the `!boxes_hold` block in `decode`.
    assert!(!decode(&format!("{old}Experience=Classic\n")).boxes_hold, "Classic keeps the original's");
    assert!(!decode(&format!("{old}BoxesHold=0\n")).boxes_hold);
    // C451. Ablation: the `!season_scroll` block in `decode`.
    assert!(!decode(&format!("{old}Experience=Classic\n")).season_scroll, "Classic keeps one letter after another");
    assert!(!decode(&format!("{old}SeasonScroll=0\n")).season_scroll);
    // C468. Ablation: the `!exit_to_menu` block in `decode`.
    assert!(!decode(&format!("{old}Experience=Classic\n")).exit_to_menu, "Classic ends the program");
    assert!(!decode(&format!("{old}ExitToMenu=0\n")).exit_to_menu);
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
