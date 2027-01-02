/// **The machine's preferences** — the original's `g_options` block, minus the
/// parts that are the world's.
///
/// # The third category, and it is a category
///
/// There are three kinds of switch in this engine and conflating any two of
/// them is a real fault:
///
/// | | where | reaches the simulation? | in the save? |
/// |---|---|---|---|
/// | a **rule** the game was started with | [`l2_kingdom::kingdom::Options`] | yes, and the lockstep digest | the world's save |
/// | a **quirk** — one of the original's defects, switched | `Options::quirks` if behavioural, [`Quirks`] if presentation | behavioural: yes. presentation: never | behavioural only |
/// | a **preference** — sound, animation, scroll speed | here | **never** | not the world's save |
///
/// A preference is what *this machine* is like, not what *this game* is. Two
/// players in a lockstep session may disagree about every field here and compute
/// identical turns, which is exactly why none of it may reach `l2-kingdom` or
/// `l2-sim` (`docs/netcode.md` D-12) and why none of it is in
/// `l2_kingdom::save`. **A debug overlay toggle belongs here too**, not on
/// `Options::quirks` and not on `Tables`: it is not a rule variation at all.
///
/// # The original keeps these in a file, and so do we
///
/// `Options_Save` (`0x004AE15F`) writes the whole `g_options` block —
/// **0x468 bytes, and the shipped `lords2.inf` is
/// single call site on the shutdown path, so the original loses every setting
/// changed that session if it crashes. `Options_Load` (`0x004AE1B8`) reads it
/// back and `Options_Validate` (`0x004AE2BD`) checks `g_optionsMagic`
/// (`0x0053F204`) against **0x7EC** *after* the read, defaulting the whole block
/// when it does not match. `[V]` on all of it.
///
/// [`crate::prefs`] is ours: the same two moments, a text file beside our
/// saves, one key per field named after the global. **`L2.INI` is not that
/// file** — `Ini_ReadConfig` (`0x0040ECC4`) reads `WindowsDir=` out of it and
/// nothing else, and nothing in the image writes it.
///
/// A new game and a load carry this block forward rather than defaulting it,
/// because `g_optTipScreens` has two writers in the image and neither is
/// `Game_NewGame` or the loader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prefs {
    /// `g_optMusic` (`0x0053F218`). Default 1 — `FUN_004AF35E` sets all three
    /// sound flags at start-up.
    pub music: bool,
    /// `g_optSoundEffects` (`0x0053F214`).
    pub effects: bool,
    /// `g_optSpeech` (`0x0053F20C`). **Defaulted twice** by
    /// `Options_SetDefaults` — `0x004AE369` and `0x004AE389` both store 1 into
    /// `0x0053F20C` — which is harmless as shipped and means one of that
    /// function's five sound lines lost its target. `docs/bugs.md` B66.
    pub speech: bool,
    /// `g_optAnimations` (`0x0053F248`) — **five reads in four functions, and
    /// every one of them is answered here**. This list used to name
    /// `Map_ClampScroll` (`0x00429B1D`), which does not read the flag.
    ///
    /// | reader | what it chooses | ours |
    /// |---|---|---|
    /// | `Screen_BattleOutcome` `0x00423241` | the tall box with the film recess, not the short one | [`crate::screens::battlefield`] |
    /// | `CastleBuild_Confirm` `0x00436B59` | `Castle1..5.smk` over the chooser | [`crate::screens::castle`] |
    /// | `Msg_DrawWindow` `0x0047309E` ×2 | the capture and ending films, each dismissing its own letter | [`crate::message::animate`] |
    /// | `Battle_CheckOutcome` `0x00477DFC` | `bat_win1.smk` … by outcome and take | [`crate::screens::battlefield`] |
    pub animations: bool,
    /// `g_optTipScreens` (`0x0053F24C`), read by `Tip_Update` (`0x00476AA7`).
    pub tip_screens: bool,
    /// `g_optToolTips` (`0x0053F250`).
    pub tool_tips: bool,
    /// `g_optScrollSpeed` (`0x0053F234`) — **0, 10, 20 … 100, eleven settings**,
    /// because `Ui_OpenSlider` is opened with step 10, minimum 0 and maximum
    /// 100 and the two arrows are the only writers. Shown as 0…10,
    /// spinner's format 1 divides by ten.
    ///
    /// `Map_ScrollThrottle` (`0x004BBBE3`) turns it into a delay:
    ///
    /// `((100 - speed) / 10) * 12 + 2` milliseconds, integer division
    /// throughout, plus 24 ms on the army-movement screen — and `q >= 10`
    /// returns early, so **only speed 0 disables scrolling**. Default 60, which
    /// is 50 ms. `[V]`
    pub scroll_speed: i32,
    /// `g_optGameSpeed` (`0x0053F230`) — the same eleven settings and the same
    /// spinner, default **90**. FUN_004BB978 reads it at `0x004BBAC3` [V]:
    /// [`crate::screen::pace::Pace`].
    pub game_speed: i32,
    /// **Ours: the debug overlay** — every marker, outline and line of our own
    /// 5 × 7 text that the original does not draw, on every screen. **Off by
    /// default**, and nothing
    /// else. Ctrl+D flips it, from anywhere, in [`crate::screen::Machine::handle`].
    ///
    /// A player: *"debug text everywhere, i'd like a toggle or hotkey."* The
    /// squares on the town square and the fields, the outline and caption over
    /// the sidebar icons, the status lines and the *NOT SIMULATED* stubs were all
    /// drawn unconditionally, so the only way to see the original's picture was
    /// to read the source.
    ///
    /// **What it does not gate**, deliberately: a fallback that runs only when a
    /// file of the install is missing (a normal install never shows one), the
    /// title page's build stamp, which exists so a report names its build,
    /// the two screens that are wholly ours (`screens::index`, `screens::menu`).
    ///
    /// A preference, so never in the save, never in the digest and never below
    /// this crate — the table above.
    pub debug_overlay: bool,
    /// `g_optFullScreen` (`0x0053F228`). `Display_Init` (`0x0042E5C0`) forces 1
    /// on any desktop that is not 8bpp. Our windowed mode is [D], C238.
    pub full_screen: bool,
    /// C259, `[D]` ours: body text in the heading face on a 3x plane. Off by default.
    pub sharp_text: bool,
    /// C282, `[D]` ours: a frame as wide as the window. On by default, as lords2-hd.
    pub wide: bool,
    /// C410, `[D]` ours, #310: saves as one list with maps; off is `Screen_SaveLoad` (`0x00414819`) as drawn. Off by default:
    /// a new install answers *Classic or Enhanced*, and `prefs::decode` turns it on for a file from before the key.
    pub save_list: bool,
    /// C454, `[D]` ours: a click on your castle opens the information panel, `0x04`; off is `Map_Click`'s (`0x0043CE1A`) building switch.
    pub castle_opens: bool,
    /// C465, `[D]` ours: an open box takes the presses that `Screen_FrameInput` (`0x0042FF10`) lets past it; off is the original's.
    pub boxes_hold: bool,
    /// C451, `[D]` ours: a season's letters about your counties as one scroll, the county named on each, and the map moving
    /// behind a letter; off is `Msg_Pump` (`0x00472E46`) and `FUN_004BB978` (`0x004BB978`).
    pub season_scroll: bool,
    /// C468, `[D]` ours: in a game, Escape and File, Quit lead to the main menu; off is `Menu_Quit`'s (`0x004343F8`) end of the program.
    pub exit_to_menu: bool,
    /// C291, `[D]` ours: the battlefield at 16-pixel cells, `FUN_004BC142`'s unused size. Off by default.
    pub battle_zoomed_out: bool,
    /// C422, `[D]` ours: the county map zoomed out. Off by default, and no row of a Classic or Enhanced card.
    pub map_zoomed_out: bool,
    /// C469, `[D]` ours: the menu bar, its menus, and the boxes, letters and pages over the map, small. Unset, they
    /// follow the window ([`Prefs::menus_small`]), which is Enhanced's start; Classic's is off.
    pub small_menus: Option<bool>,
    /// C469, `[D]` ours: the side panel, small. Off by default.
    pub small_panel: bool,
    /// C272, `[D]` ours: how this seat plays a battle. Classic is the original and the default (Q270).
    pub battle_controls: BattleControls,
    /// C315, `[D]` ours: the bugs page's choices, kept between runs; `Fixes=` in `prefs.ini`.
    /// A new game and a loaded one take `fixes` (C464); a network game's are its host's, in `Options::quirks`.
    pub fixes: l2_net::Quirks,
    pub screen_fixes: crate::game::Quirks,
    /// C464, `[D]` ours: the rule changes *Keep every original bug* took off and *Fix the bugs* ticks again; `SetAside=` in `prefs.ini`.
    pub set_aside: (l2_net::Quirks, crate::game::Quirks),
    /// C471, `[D]` ours: the player's own rule changes that Classic took off and Enhanced ticks again; `PutAway=` in `prefs.ini`.
    pub put_away: (l2_net::Quirks, crate::game::Quirks),
    /// C301, `[D]` ours: each tip screen once, ever. On by default, the maintainer's choice against
    /// the original. Off is the original: `App_WinMain` calls `FUN_00476A5D` (`00400000.c:8251`)
    /// and `g_tipShown` is outside `g_options`.
    pub tips_once: bool,
    /// C301: `g_tipShown[200..220]` as bits, bit 0 group 200; zero unless `tips_once`.
    pub tips_read: u32,
    /// [D] ours, #155: W, A, S and D pan the campaign map. On by default.
    pub wasd_pan: bool,
    /// [D] ours, #192: the window holds the pointer while it has focus. On by default.
    pub keep_pointer: bool,
    /// [D] ours, C420: ask GitHub for a newer version at the start.
    pub look_for_updates: bool,
    /// C315, `[D]` ours, #133: the first-start question was answered; `ExperienceAsked=` in `prefs.ini`.
    pub experience_asked: bool,
    /// The rest of `g_options` (`0x0053F1E0`, 0x468 bytes) we carry.
    pub kept: crate::prefs::Kept,
    /// [D] ours, C257: this install's id, generated once; a resumed network game seats by it.
    pub install: crate::net::InstallId,
}

/// `BattleControls=Classic|Modern` in `prefs.ini`: per seat, never in the save or the digest.
/// Modern is ours (`docs/battle-controls.md`); Classic is 1:1 with `Screen_FrameInput`'s `0x29` arms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BattleControls {
    #[default]
    Classic,
    Modern,
}

impl BattleControls {
    pub fn name(self) -> &'static str {
        match self {
            BattleControls::Classic => "Classic",
            BattleControls::Modern => "Modern",
        }
    }

    pub fn from_name(name: &str) -> Option<BattleControls> {
        [BattleControls::Classic, BattleControls::Modern]
            .into_iter()
            .find(|c| c.name().eq_ignore_ascii_case(name.trim()))
    }
}

impl Default for Prefs {
    /// `Options_SetDefaults` (`0x004AE310`), for the fields we carry.
    fn default() -> Prefs {
        Prefs {
            music: true,
            effects: true,
            speech: true,
            animations: true,
            tip_screens: true,
            tool_tips: true,
            scroll_speed: crate::screens::map::DEFAULT_SCROLL_SPEED,
            game_speed: 90,
            // Ours, and off: see the field.
            debug_overlay: false,
            full_screen: true,
            sharp_text: false,
            wide: true,
            save_list: false,
            castle_opens: false,
            boxes_hold: false,
            season_scroll: false,
            exit_to_menu: false,
            battle_zoomed_out: false,
            map_zoomed_out: false,
            small_menus: Some(false),
            small_panel: false,
            battle_controls: BattleControls::Classic,
            fixes: l2_net::Quirks::PLAIN,
            screen_fixes: crate::game::Quirks::plain(),
            set_aside: (l2_net::Quirks::FAITHFUL, crate::game::Quirks::default()),
            put_away: (l2_net::Quirks::FAITHFUL, crate::game::Quirks::default()),
            tips_once: true,
            tips_read: 0,
            wasd_pan: true,
            keep_pointer: true,
            look_for_updates: true,
            experience_asked: false,
            kept: crate::prefs::Kept::default(),
            install: crate::net::InstallId::NIL,
        }
    }
}

impl Prefs {
    /// C469: small menus at `window_scale`: the player's own choice, or where small ones stay two screen pixels to
    /// one of the font's, from 2560x1440 up.
    pub fn menus_small(&self, window_scale: u32) -> bool {
        self.small_menus.unwrap_or(window_scale >= 3)
    }

    /// The eleven settings both speed spinners step through.
    pub const SPEED_STEP: i32 = 10;
    pub const SPEED_MIN: i32 = 0;
    pub const SPEED_MAX: i32 = 100;

    /// Step a speed the way `Ui_SliderUp` / `Ui_SliderDown` do.
    ///
    /// **Not a clamp, a gate**: the original's arrows are
    /// `if (*v < max) *v += step` and `if (min < *v) *v -= step`,
/// already at the end does not move. That is the same shape as
    /// `l2_kingdom::mercenary::bands_in_play`'s "clamped" that turned out not to
    /// be a clamp, and it is written the original's way for the same reason.
    pub fn step_speed(value: i32, up: bool) -> i32 {
        if up {
            if value < Prefs::SPEED_MAX {
                value + Prefs::SPEED_STEP
            } else {
                value
            }
        } else if Prefs::SPEED_MIN < value {
            value - Prefs::SPEED_STEP
        } else {
            value
        }
    }
}

