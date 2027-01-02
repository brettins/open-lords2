//! **`Options_Save` (`0x004AE15F`) and `Options_Load` (`0x004AE1B8`)** — the
//! preferences file.
//!
//! # `L2.INI` is not it
//!
//! The install ships one, and it is two lines: `[Config]`, `CDDrive=.`,
//! `WindowsDir=.`. Its only reader is `Ini_ReadConfig` (`0x0040ECC4`,
//! `00400000.c:8355-8357`), which reads **`WindowsDir=` and nothing else** out
//! of it — `CDDrive=` has no reader in the image — then follows that directory
//! to `sierra.ini` for `CDRomDrives=`, `CDROM=`, `SoundChannels=`,
//! `PhysicalMem=`, `VideoSpeed=` and CPU. `[V]`. Nothing writes either file:
//! `grep PrivateProfile` over the whole decompilation finds no hit, and the
//! parser is a substring search that never looks at `[Config]` at all.
//!
//! # `lords2.inf` is
//!
//! `Options_Save` does `__write(fd, &g_options, 0x468)` — the whole preference
//! block as bytes, `004a0000.c:5978-5981`. One call site, `FUN_0049767D`
//! (`00490000.c:3084`), itself reached only from `0x0040EBFE` **after the
//! message loop ends**: a crash loses the session's settings. `Options_Load`
//! reads it back in `App_WinMain` before `App_InitWindow`
//! (`00400000.c:8221`), over defaults `Options_SetDefaults` (`0x004AE310`) has
//! just laid down, and `Options_Validate` (`0x004AE2BD`) throws the file away
//! wholesale when `g_optionsMagic` is not `0x7EC`.
//!
//! **So the tip-screens flag does persist.** `g_optTipScreens` (`0x0053F24C`)
//! is inside that block — `0x0053F1E0 + 0x6C`, under `+0x468` — and it has
//! exactly two writers in the image: `Options_SetDefaults`
//! (`004a0000.c:6090`, to 1) and `Opt_ToggleTipScreens` (`0x00434787`,
//! `00430000.c:1716`). Neither `Game_NewGame` nor the save loader touches it,
//! which is why [`crate::game::Prefs`] is carried across a new game and a load
//! rather than defaulted with the world.
//!
//! # Ours
//!
//! We do not write the original's format (`docs/environment.md`, *Where our
//! saves go*), so this is a text file beside our saves with one key per
//! `g_options` field we carry, named after the global. `Magic` is
//! `g_optionsMagic`, and a file without it is discarded the way
//! `Options_Validate` discards one.

use std::path::{Path, PathBuf};

use crate::game::Prefs;
use crate::setup::{option, SetupOptions};
use crate::text::PlayerName;

pub const FILE: &str = "prefs.ini";

/// `g_optionsMagic` (`0x0053F204`) — 0x7EC, checked by `Options_Validate`.
pub const MAGIC: i32 = 0x7EC;

/// `[Options]`, after `g_options` (`0x0053F1E0`). The original's own INI has no
/// reader that looks at a section header, so ours is a label, and [`decode`]
/// skips it the same way.
pub const SECTION: &str = "Options";

pub fn path() -> Option<PathBuf> {
    crate::saves::dir().map(|d| d.join(FILE))
}

/// Key names, each the original's global minus its `g_opt` prefix.
const KEYS: &[(&str, &str)] = &[
    ("Music", "g_optMusic 0x0053F218"),
    ("SoundEffects", "g_optSoundEffects 0x0053F214"),
    ("Speech", "g_optSpeech 0x0053F20C"),
    ("Animations", "g_optAnimations 0x0053F248"),
    ("TipScreens", "g_optTipScreens 0x0053F24C"),
    ("ToolTips", "g_optToolTips 0x0053F250"),
    ("ScrollSpeed", "g_optScrollSpeed 0x0053F234"),
    ("GameSpeed", "g_optGameSpeed 0x0053F230"),
    // [D] ours: `Prefs::debug_overlay` has no original. Nothing in the image
    // draws it, so nothing in the image persists it.
    ("DebugOverlay", "ours"),
    ("FullScreen", "g_optFullScreen 0x0053F228"),
    ("SharpText", "ours"), // [D] ours: C259 sharp text.
    ("Wide", "ours"), // [D] ours: C282 widescreen.
    ("SaveList", "ours"), // [D] ours: C410 the save screen as a list.
    ("CastleOpens", "ours"), // [D] ours: C454 a click on your castle.
    ("BoxesHold", "ours"), // [D] ours: C465 an open box holds the screen.
    ("SeasonScroll", "ours"), // [D] ours: C451 the season's letters on one scroll.
    ("ExitToMenu", "ours"), // [D] ours: C468 leaving a game.
    ("TipsOnce", "ours"), // [D] ours: C301 each tip once; the tips read are `tip::kept`'s file.
    ("TipsRead", "ours"), // [D] #187: written for the builds that read it, never read here.
    ("WasdPan", "ours"), // [D] ours: #155 WASD panning.
    ("KeepMouse", "ours"), // [D] ours: #192 pointer hold.
    ("BattleZoomedOut", "ours"), // [D] ours: C291 the zoomed-out battlefield.
    ("MapZoomedOut", "ours"), // [D] ours: C422 the zoomed-out county map.
    ("SmallMenus", "ours"), // [D] ours: C469 small menus and boxes; -1 follows the window.
    ("SmallPanel", "ours"), // [D] ours: C469 a small side panel.
    ("ExperienceAsked", "ours"), // [D] ours: C315 the first-start question, answered.
    ("LookForUpdates", "ours"), // [D] ours: C420.
];

/// [D] ours, C272: text-valued, so outside the integer `KEYS`.
const CONTROLS_KEY: &str = "BattleControls";
/// [D] ours, C315: `docs/bugs.md` entries, comma separated.
const FIXES_KEY: &str = "Fixes";
/// [D] ours, C444: `fixes::kept`.
const KEPT_BUGS_KEY: &str = "KeptBugs";
/// [D] ours, C464: `fixes::left_off`.
const LEFT_OFF_KEY: &str = "LeftOff";
/// [D] ours, C464: `Prefs::set_aside`'s rule changes.
const SET_ASIDE_KEY: &str = "SetAside";
/// [D] ours, C471: `Prefs::put_away`'s rule changes.
const PUT_AWAY_KEY: &str = "PutAway";
/// [D] ours, C315, #404: the card the rows read as when saved, or `Custom`.
const EXPERIENCE_KEY: &str = "Experience";
/// [D] ours, C315, #437: `Enhanced` when the fix list was Enhanced's when saved, whatever the card, or `Custom`.
const FIXES_FROM_KEY: &str = "FixesFrom";

/// `g_diploLetterDraft` (`0x0053F2B8`): four buffers of 200 bytes.
pub const LETTER_BYTES: usize = 200;
pub type Letter = [u8; LETTER_BYTES];

/// The rest of `g_options` that has a reader in our game. [V] layout: the
/// shipped `lords2.inf` (0x468 bytes) read against `Options_SetDefaults`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kept {
    /// `g_options+0x00`, 31 bytes, `Mem_CopyBytes(0x4DF17C, 0x53F1E0, 0x1F)`
    /// ("Player1"); page 4 edits it in place, `Edit_Begin(&g_options, 0x10, 0xC0, 0)`.
    pub player_name: PlayerName,
    /// `g_setupOpt*` `+0xA8..+0xD4`. `Setup_DefaultOptions` (`0x004AE539`) has two
    /// callers that matter: `Options_SetDefaults` and *Defaults*, `FUN_004335F0`
    /// hotspot 3. [V]
    pub setup: SetupOptions,
    /// `g_diploLetterDraft` `+0xD8`. `None` is `Options_SetDefaults`' copy of
    /// `L2.eng` group 226, `004a0000.c:6115-6129`.
    pub letters: [Option<Letter>; 4],
    /// `g_campaignMap` `0x0053F258`, `g_options+0x78`: Options_Validate zeroes it on a
    /// bad magic (004a0000.c:6060); Screen_DrawConquest 0x0041E1DD tests `< 8`. [V]
    pub campaign_map: usize,
    /// `g_campaignTrack` `0x0053F640`, `g_options+0x460`. [V]
    pub campaign_track: crate::victory::Track,
}

impl Kept {
    /// Both campaign globals sit inside the 0x468-byte block Options_Save 0x004AE15F writes.
    pub fn remember(&mut self, c: &crate::victory::Campaign) {
        self.campaign_map = c.map;
        self.campaign_track = c.track;
    }
}

impl Default for Kept {
    fn default() -> Kept {
        Kept {
            player_name: PlayerName::new(crate::text::DEFAULT_PLAYER_NAME),
            setup: SetupOptions::new(),
            letters: [None; 4],
            campaign_map: 0,
            campaign_track: crate::victory::Track::First,
        }
    }
}

/// `g_setupOpt*` in block order, `0x0053F288` step 4, to the drop-down index.
const SETUP_KEYS: [(&str, usize); 12] = [
    ("SetupOptNobles", option::NOBLES),
    ("SetupOptTimeLimit", option::TIME_LIMIT),
    ("SetupOptDifficulty", option::DIFFICULTY),
    ("SetupOptWeapons", option::WEAPONS),
    ("SetupOptArmySize", option::ARMY_SIZE),
    ("SetupOptAdvancedFarming", option::ADVANCED_FARMING),
    ("SetupOptArmiesEat", option::ARMIES_EAT),
    ("SetupOptExploration", option::EXPLORATION),
    ("SetupOptCrowns", option::CROWNS),
    ("SetupOptCountyStatus", option::COUNTY_STATUS),
    ("SetupOptCastle", option::STARTING_CASTLE),
    ("SetupOptFight", option::FIGHT),
];

pub fn letter(s: &str) -> Letter {
    let mut out = [0u8; LETTER_BYTES];
    let chars = s.chars().filter(|c| (0x20..0x100).contains(&(*c as u32)));
    // 004b0000.c:7255 FUN_0040210c(draft, 199): at most 199, the 200th byte stays NUL.
    // [D] characters below 0x20 are dropped, not cut at (Options_SetDefaults 004a0000.c:6121-6127).
    for (slot, c) in out.iter_mut().take(LETTER_BYTES - 1).zip(chars) {
        *slot = c as u8;
    }
    out
}

pub fn letter_text(l: &Letter) -> String {
    l.iter().take_while(|b| **b != 0).map(|b| *b as char).collect()
}

fn encode_kept(k: &Kept, out: &mut String) {
    for (key, i) in SETUP_KEYS {
        out.push_str(&format!("{key}={}\n", k.setup.get(i)));
    }
    out.push_str(&format!("CampaignMap={}\n", k.campaign_map));
    let track = i32::from(k.campaign_track == crate::victory::Track::Second);
    out.push_str(&format!("CampaignTrack={track}\n"));
    out.push_str(&format!("PlayerName={}\n", k.player_name.as_str()));
    for (n, l) in k.letters.iter().enumerate() {
        if let Some(l) = l {
            out.push_str(&format!("LetterDraft{}={}\n", n + 1, letter_text(l)));
        }
    }
}

/// The text keys take the whole rest of the line: a name or a letter may hold `;`.
fn set_text(k: &mut Kept, key: &str, value: &str) -> bool {
    if key == "PlayerName" {
        k.player_name = PlayerName::new(value);
        return true;
    }
    let Some(n) = key.strip_prefix("LetterDraft").and_then(|n| n.parse::<usize>().ok()) else {
        return false;
    };
    if let Some(slot) = n.checked_sub(1).and_then(|i| k.letters.get_mut(i)) {
        *slot = Some(letter(value));
    }
    true
}

fn value_of(p: &Prefs, key: &str) -> i32 {
    match key {
        "Music" => i32::from(p.music),
        "SoundEffects" => i32::from(p.effects),
        "Speech" => i32::from(p.speech),
        "Animations" => i32::from(p.animations),
        "TipScreens" => i32::from(p.tip_screens),
        "ToolTips" => i32::from(p.tool_tips),
        "ScrollSpeed" => p.scroll_speed,
        "GameSpeed" => p.game_speed,
        "DebugOverlay" => i32::from(p.debug_overlay),
        "FullScreen" => i32::from(p.full_screen),
        "SharpText" => i32::from(p.sharp_text),
        "Wide" => i32::from(p.wide),
        "SaveList" => i32::from(p.save_list),
        "CastleOpens" => i32::from(p.castle_opens),
        "BoxesHold" => i32::from(p.boxes_hold),
        "SeasonScroll" => i32::from(p.season_scroll),
        "ExitToMenu" => i32::from(p.exit_to_menu),
        "TipsOnce" => i32::from(p.tips_once),
        "TipsRead" => p.tips_read as i32,
        "WasdPan" => i32::from(p.wasd_pan),
        "KeepMouse" => i32::from(p.keep_pointer),
        "BattleZoomedOut" => i32::from(p.battle_zoomed_out),
        "MapZoomedOut" => i32::from(p.map_zoomed_out),
        "SmallMenus" => p.small_menus.map_or(-1, i32::from),
        "SmallPanel" => i32::from(p.small_panel),
        "ExperienceAsked" => i32::from(p.experience_asked),
        "LookForUpdates" => i32::from(p.look_for_updates),
        _ => 0,
    }
}

fn set(p: &mut Prefs, key: &str, v: i32) {
    match key {
        "Music" => p.music = v != 0,
        "SoundEffects" => p.effects = v != 0,
        "Speech" => p.speech = v != 0,
        "Animations" => p.animations = v != 0,
        "TipScreens" => p.tip_screens = v != 0,
        "ToolTips" => p.tool_tips = v != 0,
        "ScrollSpeed" => p.scroll_speed = clamp_speed(v),
        "GameSpeed" => p.game_speed = clamp_speed(v),
        "DebugOverlay" => p.debug_overlay = v != 0,
        "FullScreen" => p.full_screen = v != 0,
        "SharpText" => p.sharp_text = v != 0,
        "Wide" => p.wide = v != 0,
        "SaveList" => p.save_list = v != 0,
        "CastleOpens" => p.castle_opens = v != 0,
        "BoxesHold" => p.boxes_hold = v != 0,
        "SeasonScroll" => p.season_scroll = v != 0,
        "ExitToMenu" => p.exit_to_menu = v != 0,
        "TipsOnce" => p.tips_once = v != 0,
        "WasdPan" => p.wasd_pan = v != 0,
        "KeepMouse" => p.keep_pointer = v != 0,
        "BattleZoomedOut" => p.battle_zoomed_out = v != 0,
        "MapZoomedOut" => p.map_zoomed_out = v != 0,
        "SmallMenus" => p.small_menus = (v >= 0).then_some(v != 0),
        "SmallPanel" => p.small_panel = v != 0,
        "ExperienceAsked" => p.experience_asked = v != 0,
        "LookForUpdates" => p.look_for_updates = v != 0,
        "CampaignMap" => p.kept.campaign_map = v.max(0) as usize,
        "CampaignTrack" => p.kept.campaign_track = if v == 1 { crate::victory::Track::Second } else { crate::victory::Track::First },
        _ => {
            if let Some((_, i)) = SETUP_KEYS.iter().find(|(k, _)| *k == key) {
                p.kept.setup.set(*i, v.max(0) as usize);
            }
        }
    }
}

/// [D] ours. `Options_Validate` forces two fields after the read and clamps
/// neither speed; a spinner whose value is off its eleven steps is a defect a
/// hand-edited file would introduce and the original could not.
fn clamp_speed(v: i32) -> i32 {
    v.clamp(Prefs::SPEED_MIN, Prefs::SPEED_MAX)
}

pub fn encode(p: &Prefs) -> String {
    let mut out = format!("[{SECTION}]\nMagic={MAGIC}\n");
    for (key, origin) in KEYS {
        out.push_str(&format!("{key}={}\t; {origin}\n", value_of(p, key)));
    }
    out.push_str(&format!("{CONTROLS_KEY}={}\t; ours, C272\n", p.battle_controls.name()));
    out.push_str(&format!("{FIXES_KEY}={}\t; ours, C315\n", crate::game::fixes::ids(p)));
    out.push_str(&format!("{KEPT_BUGS_KEY}={}\t; ours, C444\n", crate::game::fixes::kept(p)));
    out.push_str(&format!("{LEFT_OFF_KEY}={}\t; ours, C464\n", crate::game::fixes::left_off(p)));
    for (key, (fixes, screen_fixes), origin) in [(SET_ASIDE_KEY, p.set_aside, "C464"), (PUT_AWAY_KEY, p.put_away, "C471")] {
        let taken = crate::game::fixes::changes_taken(&Prefs { fixes, screen_fixes, ..*p });
        out.push_str(&format!("{key}={taken}\t; ours, {origin}\n"));
    }
    let card = crate::game::Experience::of(p).map_or("Custom", |e| e.name());
    out.push_str(&format!("{EXPERIENCE_KEY}={card}\t; ours, C315\n"));
    let from = if crate::game::fixes_are_enhanced(p) { "Enhanced" } else { "Custom" };
    out.push_str(&format!("{FIXES_FROM_KEY}={from}\t; ours, C315\n"));
    encode_kept(&p.kept, &mut out);
    if !p.install.is_nil() {
        out.push_str(&format!("InstallId={}\n", p.install.to_hex()));
    }
    out
}

fn before_comment(value: &str) -> &str {
    value.split(';').next().unwrap_or("")
}

/// `Options_SetDefaults` then the file over it, then `Options_Validate`:
/// a wrong or missing `Magic` keeps the defaults whole.
pub fn decode(text: &str) -> Prefs {
    // C444: a file from before the question, `ExperienceAsked` absent, is asked once.
    // The fixes start from none: `Fixes=` lists them, and `carry_forward` compares that list.
    let mut p = Prefs { fixes: l2_net::Quirks::FAITHFUL, screen_fixes: crate::game::Quirks::default(), ..Prefs::default() };
    let (mut aside, mut away) = (p, p);
    let mut magic = None;
    let mut card = crate::game::Written::Absent;
    let mut fixes_from = None;
    let (mut kept_bugs, mut left_off) = (None, None);
    let (mut save_list, mut castle_opens, mut boxes_hold, mut season_scroll, mut exit_to_menu) = (false, false, false, false, false);
    let mut small_menus = false;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        let key = key.trim();
        if key.starts_with(['[', ';']) || set_text(&mut p.kept, key, value) {
            continue;
        }
        if key == CONTROLS_KEY {
            let name = before_comment(value);
            p.battle_controls = crate::game::BattleControls::from_name(name).unwrap_or_default();
            continue;
        }
        if key == FIXES_KEY {
            crate::game::fixes::read(&mut p, before_comment(value));
            continue;
        }
        if key == KEPT_BUGS_KEY {
            kept_bugs = Some(before_comment(value));
            continue;
        }
        if key == LEFT_OFF_KEY {
            left_off = Some(before_comment(value));
            continue;
        }
        if key == SET_ASIDE_KEY {
            crate::game::fixes::read(&mut aside, before_comment(value));
            continue;
        }
        if key == PUT_AWAY_KEY {
            crate::game::fixes::read(&mut away, before_comment(value));
            continue;
        }
        if key == EXPERIENCE_KEY {
            card = crate::game::Written::parse(before_comment(value));
            continue;
        }
        if key == FIXES_FROM_KEY {
            fixes_from = Some(before_comment(value).trim() == "Enhanced");
            continue;
        }
        if key == "InstallId" {
            p.install = crate::net::InstallId::from_hex(value).unwrap_or_default();
            continue;
        }
        let value = before_comment(value).trim();
        let Ok(v) = value.parse::<i32>() else { continue };
        if key == "Magic" {
            magic = Some(v);
        } else {
            save_list |= key == "SaveList";
            castle_opens |= key == "CastleOpens";
            boxes_hold |= key == "BoxesHold";
            season_scroll |= key == "SeasonScroll";
            small_menus |= key == "SmallMenus";
            exit_to_menu |= key == "ExitToMenu";
            set(&mut p, key, v);
        }
    }
    // C410, C451, C454, C465, C468, C469: a file from before one of these keys takes it unless it chose Classic.
    let enhanced = card != crate::game::Written::Card(crate::game::Experience::Classic);
    if !save_list {
        p.save_list = enhanced;
    }
    if !castle_opens {
        p.castle_opens = enhanced;
    }
    if !boxes_hold {
        p.boxes_hold = enhanced;
    }
    if !season_scroll {
        p.season_scroll = enhanced;
    }
    if !small_menus {
        p.small_menus = if enhanced { None } else { Some(false) };
    }
    if !exit_to_menu {
        p.exit_to_menu = enhanced;
    }
    crate::game::carry_forward(&mut p, card, fixes_from);
    crate::game::fixes::fix_plain(&mut p, kept_bugs);
    crate::game::fixes::join_newer(&mut p, left_off);
    crate::game::fixes::join_newer(&mut aside, left_off);
    p.set_aside = (aside.fixes, aside.screen_fixes);
    p.put_away = (away.fixes, away.screen_fixes);
    if magic == Some(MAGIC) { p } else { Prefs::default() }
}

/// `Options_Load`, called once at start-up. A missing file leaves the defaults,
/// which is the original's `__open` returning -1.
pub fn load() -> Prefs {
    let Some(path) = path() else { return Prefs::default() };
    let text = std::fs::read_to_string(&path).ok();
    Prefs { tips_read: crate::tip::kept::load(&path, text.is_some()), ..text.as_deref().map_or_else(Prefs::default, decode) }
}

/// `Options_Save`. [D] ours: called whenever the block changes, not once after
/// the loop (`0x0040EBFE`), so a crash keeps the session's settings. C238.
pub fn save(p: &Prefs) -> Result<PathBuf, crate::saves::Error> {
    write(p, remembered_install().as_deref())
}

/// [D] ours, no `g_options` field: where the install was found. `crate::install`.
pub const INSTALL_KEY: &str = "InstallDir";

pub fn remembered_install() -> Option<PathBuf> {
    install_in(&std::fs::read_to_string(path()?).ok()?)
}

fn install_in(text: &str) -> Option<PathBuf> {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == INSTALL_KEY)
        .map(|(_, v)| PathBuf::from(v.trim()))
        .filter(|p| !p.as_os_str().is_empty())
}

pub fn remember_install(p: &Prefs, dir: &Path) -> Result<PathBuf, crate::saves::Error> {
    write(p, Some(dir))
}

fn write(p: &Prefs, install: Option<&Path>) -> Result<PathBuf, crate::saves::Error> {
    let path = path().ok_or(crate::saves::Error::NoDirectory)?;
    let mut text = encode(p);
    if let Some(d) = install {
        text.push_str(&format!("{INSTALL_KEY}={}\n", d.display()));
    }
    // [D] C301, #187: the record first; its failure waits for `Options_Save` 0x004AE15F's own write.
    let kept = crate::tip::kept::save(&path, p.tips_read);
    crate::saves::replace(&path, text.as_bytes())?;
    kept?;
    Ok(path)
}

#[cfg(test)]
#[path = "prefs_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "prefs_size_tests.rs"]
mod size_tests;
