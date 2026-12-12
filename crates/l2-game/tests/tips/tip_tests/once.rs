use super::*;
use l2_game::game::Prefs;

/// C301, #187. Ablate the `tip::dismissed` call in `message::dismiss`, or its `tips_once` block:
/// nothing reaches `prefs.ini`. Move the two lines into `tip::show`: a tip nobody closed is kept.
#[test]
fn a_tip_closed_is_in_the_preferences_that_tick_and_only_with_the_switch() {
    let (mut g, a, mut m) = campaign();
    g.prefs.tips_once = false;
    ticks_until_posted(&mut m, &mut g, &a, 40).expect("Game Objectives");
    assert_eq!(open_group(&g), Some(200));
    l2_game::message::dismiss(&mut g);
    assert_eq!(g.prefs.tips_read, 0, "the original keeps no record: g_tipShown is outside g_options");

    let (mut g, a, mut m) = campaign();
    assert!(g.prefs.tips_once, "C301: the default");
    ticks_until_posted(&mut m, &mut g, &a, 40).expect("Game Objectives");
    assert_eq!(g.prefs.tips_read, 0, "posted and not yet closed: a kill here shows it again");
    l2_game::message::dismiss(&mut g);
    assert_eq!(g.prefs.tips_read, 0b1, "group 200 is bit 0, set by Msg_Dismiss 0x00476768");
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tips-once-closed");
    let _ = std::fs::remove_dir_all(&dir);
    let _scope = l2_game::saves::scoped_dir(&dir);
    l2_game::prefs::save(&g.prefs).expect("a scoped folder");
    assert_eq!(l2_game::prefs::load().tips_read, 0b1, "on disk with the preferences");
}

/// C301. Ablate `tip::recall`'s body, or its `tips_once` test.
#[test]
fn the_next_run_skips_the_tips_already_read() {
    let kept = Prefs { tips_once: true, tips_read: 0b11, ..Prefs::default() };
    let (mut g, a, mut m) = campaign();
    g.prefs = kept;
    tip::recall(&mut g);
    assert!(g.tips.shown(200) && g.tips.shown(201) && !g.tips.shown(202));
    assert_eq!(ticks_until_posted(&mut m, &mut g, &a, 40), Some(21), "App_WinMain's twenty frames still run");
    assert_eq!(open_group(&g), Some(202), "200 and 201 were read in an earlier run");
    l2_game::message::dismiss(&mut g);
    assert_eq!(g.prefs.tips_read, 0b111);

    let (mut g, a, mut m) = campaign();
    g.prefs = Prefs { tips_once: false, tips_read: 0b11, ..Prefs::default() };
    tip::recall(&mut g);
    ticks_until_posted(&mut m, &mut g, &a, 40).expect("a tip");
    assert_eq!(open_group(&g), Some(200), "off: FUN_00476A5D from App_WinMain, every tip again");
}

#[test]
fn the_read_bits_are_g_tip_shown_from_group_200() {
    assert_eq!(tip::READ_MASK, 0xF_FFFF, "0x14 groups, FUN_00476A5D's loop bound");
    let t = Tips::having_read(0b1000_0000_0101);
    assert!(t.shown(200) && t.shown(202) && t.shown(211) && !t.shown(201));
    assert_eq!(t.read(), 0b1000_0000_0101);
    assert_eq!(t.delay(), 0x14);
}

/// C301, #187. Ablate `kept::save` in `prefs::write`, the `had_prefs` arm of `kept::load`, or
/// the `"TipsOnce"` arm of `prefs::set`.
#[test]
fn the_tips_read_are_kept_in_a_file_an_older_build_does_not_write() {
    use l2_game::prefs::{self, decode, encode};
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tips-once-kept");
    let _ = std::fs::remove_dir_all(&dir);
    let _scope = l2_game::saves::scoped_dir(&dir);
    let d = Prefs::default();
    assert_eq!((d.tips_once, d.tips_read), (true, 0), "C301: on by default");
    assert_eq!(prefs::load().tips_read, 0, "a new install: no prefs.ini, nothing read");

    let p = Prefs { tips_read: 0b101, ..d };
    prefs::save(&p).expect("a scoped folder");
    assert_eq!(prefs::load(), p);
    assert!(encode(&p).contains("\nTipsRead=5\t"), "#187: still written, for a build of #198 that reads it");
    assert_eq!(decode(&encode(&p)).tips_read, 0, "and never read");
    let ini = prefs::path().expect("scoped");
    let old: String = encode(&p).lines().filter(|l| !l.starts_with("Tips")).map(|l| format!("{l}\n")).collect();
    std::fs::write(&ini, old).unwrap();
    assert_eq!(prefs::load().tips_read, 0b101, "a build from before #198 rewrote prefs.ini; the record is not in it");

    std::fs::remove_file(dir.join(tip::kept::FILE)).unwrap();
    std::fs::write(&ini, format!("{}TipsRead=135\n", encode(&d))).unwrap();
    assert_eq!(prefs::load().tips_read, tip::READ_MASK, "played before the record existed: every tip read");
    std::fs::write(dir.join(tip::kept::FILE), "-1").unwrap();
    assert_eq!(prefs::load().tips_read, tip::READ_MASK, "an unreadable record is no record");

    assert!(decode("[Options]\nMagic=2028\n").tips_once, "a file from before the key reads as the default");
    assert!(!decode(&encode(&Prefs { tips_once: false, ..d })).tips_once, "No survives the file");
}

/// Moved from `prefs.rs` for its size cap. Ablate the `"TipScreens"` arm of `prefs::set`.
#[test]
fn the_tip_screens_toggle_comes_back_off() {
    use l2_game::prefs::{decode, encode};
    let text = encode(&Prefs { tip_screens: false, ..Prefs::default() });
    assert!(!decode(&text).tip_screens, "the flag the player turned off came back on");
    assert!(Prefs::default().tip_screens, "Options_SetDefaults 004a0000.c:6090 sets it");
}
