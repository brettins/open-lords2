mod handlers;
pub use handlers::*;

use super::*;
use super::words::*;
use l2_view::chrome::system;
use crate::input::Rect;
use crate::press::{Kind, Widget};

/// `L2.eng` group 50 — *"Advanced options."* and its four rows. **Verified
/// against the words**, not against the indices existing: index 0 is
/// *"Advanced options."*, 1 *"Advanced farming"*, 2 *"Army foraging"*, 3
/// *"Exploration"*, 4 *"Fight humans only?"*, and the group holds exactly five
/// strings.
pub const GROUP_ADVANCED: usize = 50;
/// `L2.eng` group 51 — *"Sounds"*, *"Music"*, *"Sound effects"*, *"Speech"*.
pub const GROUP_SOUND: usize = 51;
/// `L2.eng` group 52 — *"Display options"*, *"Animations"*, *"Full screen"*,
/// *"(F5 key re-sizes window to 640x480)"*. Exactly four. Verified against the
/// words.
pub const GROUP_DISPLAY: usize = 52;
/// `L2.eng` group 45 — *"Help Options"*, *"Tip screens"*, *"Tool tips"*,
/// *"Start game help"*. Exactly four. Verified against the words.
pub const GROUP_HELP: usize = 45;

/// `L2.eng` group 18's index 2, *"Cancel"*, is drawn by none of these four painters. **[V]**
pub use crate::shell::YES_NO_GROUP;
/// `L2.eng` group 19 — **`On` / `Off` / `Cancel`**, three strings, and again
/// index 2 is unused here.
pub const GROUP_ON_OFF: usize = 19;

pub const DISPLAY_F5_NOTE: usize = 3;
/// `(0x48, 0x108)` in `Screen_DisplayOptions`; C290 keeps it above the divider.
pub const DISPLAY_F5_NOTE_AT: (i32, i32) = (0x48, 0x108);

/// [D] C283: a row of ours is the originals' pitch, 0x20.
pub const OURS_ROW_H: i32 = 0x20;

/// [D] C290: one row slot under the original's last row, holding [`OURS_CAPTION`].
pub const DIVIDER_H: i32 = OURS_ROW_H;
/// [D] C290: our words; no `L2.eng` group names the rows of ours.
pub const OURS_CAPTION: &str = "OpenLords2 Enhancements";
/// [D] C290: the divider's top on Display, a body line under the F5 note.
pub const DISPLAY_DIVIDER_Y: i32 = DISPLAY_F5_NOTE_AT.1 + 0x18;
/// [D] C290: Display's first row of ours; a painter's widget sits 4 above its label (0xF0, 236).
const DISPLAY_OURS_Y: i32 = DISPLAY_DIVIDER_Y + DIVIDER_H;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// `g_optAdvancedFarming` (`0x0053F25C`), `Opt_ToggleAdvancedFarming`
    /// (`0x00434556`).
    AdvancedFarming,
    /// `g_optArmiesEat` (`0x0053F260`), `Opt_ToggleArmyForaging`
    /// (`0x004345D0`).
    ArmyForaging,
    /// `g_optExploration` (`0x0053F264`), `Opt_ToggleExploration`
    /// (`0x00434693`).
    Exploration,
    /// `g_optFightHumansOnly` (`0x0053F284`), `Opt_ToggleFightHumansOnly`
    /// (`0x0043470D`). **Stored inverted** — the byte is 0 when the option
    /// displays *Yes* — and kept as the byte so the sense cannot drift from the
    /// binary's.
    FightHumansOnly,
    /// [D] ours, C455: `Options::siege_pack_events`.
    SiegePackEvents,
    /// `g_optMusic` (`0x0053F218`), `Opt_ToggleMusic` (`0x004349A4`).
    Music,
    /// `g_optSoundEffects` (`0x0053F214`), `Opt_ToggleSoundEffects`
    /// (`0x00434A29`).
    SoundEffects,
    /// `g_optSpeech` (`0x0053F20C`), `Opt_ToggleSpeech` (`0x00434A9A`).
    Speech,
    /// `g_optAnimations` (`0x0053F248`), `Opt_ToggleAnimations`
    /// (`0x00434AD5`).
    Animations,
    /// `g_optFullScreen` (`0x0053F228`), `Opt_ToggleFullScreen`
    /// (`0x00434B10`), its mode-switch branch: C283.
    FullScreen,
    /// `g_optTipScreens` (`0x0053F24C`), `Opt_ToggleTipScreens`
    /// (`0x00434787`).
    TipScreens,
    /// `g_optToolTips` (`0x0053F250`), `Opt_ToggleToolTips` (`0x004347C7`).
    ToolTips,
    /// `Opt_GameHelpContents` (`0x00434942`) — `WinHelpA(hwnd, "l2help.hlp",
    /// HELP_CONTENTS, 1)`. **A button, not a toggle**; ours opens [`crate::screens::help`] [D].
    StartGameHelp,
    /// [D] ours, C282 / C283: `Prefs::wide`.
    Wide,
    /// [D] ours, C259 / C283: `Prefs::sharp_text`.
    SharpText,
    /// [D] ours, C291: `Prefs::battle_zoomed_out`, the same switch as Z in a battle.
    BattleZoom,
    /// [D] ours, C422: `Prefs::map_zoomed_out`, the same switch as Z on the county map.
    MapZoom,
    /// [D] ours, C272 / C283: `Prefs::battle_controls`, on when Modern.
    BattleControls,
    /// [D] ours, C301: `Prefs::tips_once`, Yes by default.
    TipsOnce,
    /// [D] ours, #155: `Prefs::wasd_pan`.
    WasdPan,
    /// [D] ours, #192: `Prefs::keep_pointer`.
    KeepPointer,
    /// [D] ours, C469: `Prefs::menus_small`.
    SmallMenus,
    /// [D] ours, C469: `Prefs::small_panel`.
    SmallPanel,
    /// [D] ours, C471: `Experience::of`; Custom when it is neither.
    Mode,
}

/// A row's label: an index into the page's `L2.eng` group, or ours where the
/// original has no such row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    Eng(usize),
    Ours(&'static str),
}

#[derive(Debug, Clone, Copy)]
pub struct Row {
    /// Index 0 is the heading, so an `Eng` row is never 0.
    pub label: Label,
    pub label_at: (i32, i32),
    pub state_x: i32,
    pub widget_at: (i32, i32),
    /// **The kind byte at `+0x0F` of the row's widget record**, and every one
    /// of the twelve is **5**: `Widget_Test` shows the pressed picture on the
    /// press and runs the `Opt_Toggle*` handler **twenty frames later**, out
    /// of its countdown loop. `node tools/oracle/kinds.js` lists all twelve
    /// under `widget 5`, and `crates/l2-game/tests/arms.rs` reads the byte out
    /// of the player's own `Lords2.exe`.
    pub kind: Kind,
    pub words: Words,
    pub setting: Setting,
}

impl Row {
    pub fn hit(&self) -> Rect {
        Rect::new(self.widget_at.0, self.widget_at.1, WIDGET, WIDGET)
    }

    pub fn widget(&self) -> Widget {
        Widget::new(self.hit(), self.kind)
    }

    pub fn is_ours(&self) -> bool {
        matches!(self.label, Label::Ours(_))
    }

    pub fn is_button(&self) -> bool {
        self.setting == Setting::StartGameHelp
    }
}

pub(super) const WIDGET: i32 = 24;

/// **`System.pl8` frame 25**, the `+0x04` base frame of all twelve widget
/// records (`node tools/oracle/kinds.js`: `f25` on every `Opt_*` row), and
/// `Widget_Draw` (`0x0040CFD2`) draws `base + 1` while the press timer runs.
pub const WIDGET_FRAME: usize = 25;

/// [D] C241: the help viewer's arrows, the save box's (`SaveLoad_Scroll` `0x00434346`), right of the
/// heading and clear of every row.
pub const QUIRK_SCROLL: [(i32, i32, usize); 2] = [(0x248, 0x38, system::SCROLL_UP), (0x248, 0x58, system::SCROLL_DOWN)];
/// [D] #276, C444: the lines of `Fntl2_9.pl8` in view, the first page not ending on a heading.
pub const QUIRK_ROWS: usize = 24;
/// [D] #276, #371, C444: a column's lines drawn fine, `quirk_lay`. The page is `NEAR`'s whole height, so no more fit.
pub const QUIRK_ROWS_FINE: usize = 38;

/// Screen `0x39` — `Screen_AdvancedOptions` (`0x00414F68`), `L2.eng` group 50.
///
/// Group 50 holds **five** strings — a heading and four rows — and the widget
/// table `g_advancedOptWidgets` holds **four** records. *"Fight humans only?"*
/// is the fourth, it is on this panel, and it changes a rule
/// (`FUN_004A6A30` auto-resolves a battle the local player is not in when the
/// byte is 0). `[V]`, both counts.
const ADVANCED: &[Row] = &[
    Row {
        label: Label::Eng(1),
        label_at: (0x60, 0xA0),
        state_x: 0x140,
        widget_at: (280, 156),
        kind: crate::arm!("0x00434556/opt-advanced-farming", Delayed),
        words: Words::YesNo,
        setting: Setting::AdvancedFarming,
    },
    Row {
        label: Label::Eng(2),
        label_at: (0x60, 0xC0),
        state_x: 0x140,
        widget_at: (280, 188),
        kind: crate::arm!("0x004345D0/opt-army-foraging", Delayed),
        words: Words::YesNo,
        setting: Setting::ArmyForaging,
    },
    Row {
        label: Label::Eng(3),
        label_at: (0x60, 0xE0),
        state_x: 0x140,
        widget_at: (280, 220),
        kind: crate::arm!("0x00434693/opt-exploration", Delayed),
        words: Words::YesNo,
        setting: Setting::Exploration,
    },
    Row {
        label: Label::Eng(4),
        label_at: (0x60, 0x100),
        state_x: 0x140,
        widget_at: (280, 252),
        kind: crate::arm!("0x0043470D/opt-fight-humans-only", Delayed),
        words: Words::YesNo,
        setting: Setting::FightHumansOnly,
    },
];

/// [D] ours, C471: named and laid out as `Screen_AdvancedOptions` (`0x00414F68`), four rows there and seven here. No painter, no group.
/// `Screen_AdvancedOptions` has its heading 4 pixels under the roll and its last row 18 above the other; here both are 19.
pub const ENHANCED_DOWN: i32 = 15;
/// The rows past `Screen_AdvancedOptions`'s four.
pub const ENHANCED_MORE: i32 = (ENHANCED.len() - ADVANCED.len()) as i32;
pub const ENHANCED_HEADING: &str = "Enhanced options.";
const fn enhanced_row(first: (i32, i32), n: i32) -> (i32, i32) {
    (first.0, first.1 + ENHANCED_DOWN + OURS_ROW_H * n)
}
const ENHANCED: &[Row] = &[
    Row {
        label: Label::Ours("Mode"),
        label_at: enhanced_row(ADVANCED[0].label_at, 0),
        state_x: ADVANCED[0].state_x,
        widget_at: enhanced_row(ADVANCED[0].widget_at, 0),
        kind: crate::arm!("ours/opt-mode", Delayed),
        words: Words::Controls,
        setting: Setting::Mode,
    },
    Row {
        label: Label::Ours("Battle controls"),
        label_at: enhanced_row(ADVANCED[0].label_at, 1),
        state_x: ADVANCED[0].state_x,
        widget_at: enhanced_row(ADVANCED[0].widget_at, 1),
        kind: crate::arm!("ours/opt-battle-controls", Delayed),
        words: Words::Controls,
        setting: Setting::BattleControls,
    },
    Row {
        label: Label::Ours("Siege Pack events"),
        label_at: enhanced_row(ADVANCED[0].label_at, 2),
        state_x: ADVANCED[0].state_x,
        widget_at: enhanced_row(ADVANCED[0].widget_at, 2),
        kind: crate::arm!("ours/opt-siege-pack-events", Delayed),
        words: Words::YesNo,
        setting: Setting::SiegePackEvents,
    },
    Row {
        label: Label::Ours("Keep mouse in game"),
        label_at: enhanced_row(ADVANCED[0].label_at, 3),
        state_x: ADVANCED[0].state_x,
        widget_at: enhanced_row(ADVANCED[0].widget_at, 3),
        kind: crate::arm!("ours/opt-keep-pointer", Delayed),
        words: Words::YesNo,
        setting: Setting::KeepPointer,
    },
    Row {
        label: Label::Ours("WASD scrolls map"),
        label_at: enhanced_row(ADVANCED[0].label_at, 4),
        state_x: ADVANCED[0].state_x,
        widget_at: enhanced_row(ADVANCED[0].widget_at, 4),
        kind: crate::arm!("ours/opt-wasd-pan", Delayed),
        words: Words::OnOff,
        setting: Setting::WasdPan,
    },
    Row {
        label: Label::Ours("Menus"),
        label_at: enhanced_row(ADVANCED[0].label_at, 5),
        state_x: ADVANCED[0].state_x,
        widget_at: enhanced_row(ADVANCED[0].widget_at, 5),
        kind: crate::arm!("ours/opt-small-menus", Delayed),
        words: Words::Sizes,
        setting: Setting::SmallMenus,
    },
    Row {
        label: Label::Ours("Side panel"),
        label_at: enhanced_row(ADVANCED[0].label_at, 6),
        state_x: ADVANCED[0].state_x,
        widget_at: enhanced_row(ADVANCED[0].widget_at, 6),
        kind: crate::arm!("ours/opt-small-panel", Delayed),
        words: Words::Sizes,
        setting: Setting::SmallPanel,
    },
];

/// Screen `0x42` — `Screen_SoundOptions` (`0x0041515C`), `L2.eng` group 51.
///
/// **Three flags and no volumes.** `Ui_OpenSlider` has exactly two call sites in
/// the whole executable — game speed and scroll speed — so group 12's
/// *"Adjusting music level"*, *"Adjusting sound level"* and *"Number of
/// samples"* are unreachable strings, and the three percentages behind them
/// (`g_options+0x3C`, `+0x40`, `+0x44`) are written to the preferences file on
/// every exit and read by one function whose only caller passes the mode that
/// draws none of them. Inventing a mixer here would be inventing a surface.
///
/// `[V]`
const SOUND: &[Row] = &[
    Row {
        label: Label::Eng(1),
        label_at: (0x60, 0xA0),
        state_x: 0x140,
        widget_at: (280, 156),
        kind: crate::arm!("0x004349A4/opt-music", Delayed),
        words: Words::OnOff,
        setting: Setting::Music,
    },
    Row {
        label: Label::Eng(2),
        label_at: (0x60, 0xC0),
        state_x: 0x140,
        widget_at: (280, 188),
        kind: crate::arm!("0x00434A29/opt-sound-effects", Delayed),
        words: Words::OnOff,
        setting: Setting::SoundEffects,
    },
    Row {
        label: Label::Eng(3),
        label_at: (0x60, 0xE0),
        state_x: 0x140,
        widget_at: (280, 220),
        kind: crate::arm!("0x00434A9A/opt-speech", Delayed),
        words: Words::OnOff,
        setting: Setting::Speech,
    },
];

/// Screen `0x43` — `Screen_DisplayOptions` (`0x004152EA`), `L2.eng` group 52.
///
/// Two rows **and two different word pairs**: *Animations* is On/Off (group 19)
/// and *Full screen* is Yes/No (group 18), on the same panel. Group 52 index 3,
/// *"(F5 key re-sizes window to 640x480)"*, is drawn only while the game is
/// windowed. `[V]` The rows after them are ours, C283.
const DISPLAY: &[Row] = &[
    Row {
        label: Label::Eng(1),
        label_at: (0x60, 0xD0),
        state_x: 0x140,
        widget_at: (280, 204),
        kind: crate::arm!("0x00434AD5/opt-animations", Delayed),
        words: Words::OnOff,
        setting: Setting::Animations,
    },
    Row {
        label: Label::Eng(2),
        label_at: (0x60, 0xF0),
        state_x: 0x140,
        widget_at: (280, 236),
        kind: crate::arm!("0x00434B10/opt-full-screen", Delayed),
        words: Words::YesNo,
        setting: Setting::FullScreen,
    },
    Row {
        label: Label::Ours("Wide screen"),
        label_at: (0x60, DISPLAY_OURS_Y),
        state_x: 0x140,
        widget_at: (280, DISPLAY_OURS_Y - 4),
        kind: crate::arm!("ours/opt-wide", Delayed),
        words: Words::YesNo,
        setting: Setting::Wide,
    },
    Row {
        label: Label::Ours("Sharp text"),
        label_at: (0x60, DISPLAY_OURS_Y + OURS_ROW_H),
        state_x: 0x140,
        widget_at: (280, DISPLAY_OURS_Y - 4 + OURS_ROW_H),
        kind: crate::arm!("ours/opt-sharp-text", Delayed),
        words: Words::OnOff,
        setting: Setting::SharpText,
    },
    Row {
        label: Label::Ours("Map zoom-out (Z)"),
        label_at: (0x60, DISPLAY_OURS_Y + OURS_ROW_H * 2),
        state_x: 0x140,
        widget_at: (280, DISPLAY_OURS_Y - 4 + OURS_ROW_H * 2),
        kind: crate::arm!("ours/opt-map-zoom", Delayed),
        words: Words::YesNo,
        setting: Setting::MapZoom,
    },
    Row {
        label: Label::Ours("Battle zoom-out (Z)"),
        label_at: (0x60, DISPLAY_OURS_Y + OURS_ROW_H * 3),
        state_x: 0x140,
        widget_at: (280, DISPLAY_OURS_Y - 4 + OURS_ROW_H * 3),
        kind: crate::arm!("ours/opt-battle-zoom", Delayed),
        words: Words::YesNo,
        setting: Setting::BattleZoom,
    },
];

/// Screen `0x31` — `Screen_HelpOptions` (`0x004154EA`), `L2.eng` group 45.
///
/// The third row is a **button, not a toggle**: its widget's callback is
/// `Opt_GameHelpContents` (`0x00434942`), and its widget sits at a different x
/// from the two above it because it is not in the state column.
const HELP: &[Row] = &[
    Row {
        label: Label::Eng(1),
        label_at: (0x80, 0xC0),
        state_x: 0x120,
        widget_at: (240, 188),
        kind: crate::arm!("0x00434787/opt-tip-screens", Delayed),
        words: Words::YesNo,
        setting: Setting::TipScreens,
    },
    Row {
        label: Label::Eng(2),
        label_at: (0x80, 0xE0),
        state_x: 0x120,
        widget_at: (240, 220),
        kind: crate::arm!("0x004347C7/opt-tool-tips", Delayed),
        words: Words::YesNo,
        setting: Setting::ToolTips,
    },
    Row {
        label: Label::Eng(3),
        label_at: (0x80, 0x100),
        state_x: 0x120,
        widget_at: (288, 252),
        kind: crate::arm!("0x00434942/opt-game-help-contents", Delayed),
        words: Words::YesNo,
        setting: Setting::StartGameHelp,
    },
    Row {
        label: Label::Ours("Tips once"),
        label_at: (0x80, 0x100 + DIVIDER_H + OURS_ROW_H),
        state_x: 0x120,
        widget_at: (240, 252 + DIVIDER_H + OURS_ROW_H),
        kind: crate::arm!("ours/opt-tips-once", Delayed),
        words: Words::YesNo,
        setting: Setting::TipsOnce,
    },
];

