//! Twenty-nine screens are identified in `docs/screens-county.md` §1 and five
//! are implemented. The rest are shells: each one loads **the `.pl8` its
//! painter loads** and draws **the `L2.eng` group its painter draws**, at the
//! coordinates read out of that painter, with nothing behind it. A shell is a
//! real surface with no logic, not a mock-up.
//!
//! The management screens run under the campaign palette. The front end does
//! not: `gateway.256`, `merchant.256`, `armoury.256`, `cas_back.256`,
//! `custom.256`, `skirmish.256` and `score1.256` are each read into the display
//! palette by the screen that wants them (`File_ReadChunk("gateway.256",
//! 0x004EA8A0, 0x300)` then `Palette_Set`). A canvas of palette indices is
//! meaningless without knowing which one, so [`Screen::palette`] names it and
//! the presenter asks the top screen.

mod assets;
#[cfg(test)]
use assets::*;
mod drawing;
pub use drawing::*;

pub mod eng;
pub mod font;
pub mod noun;

use std::collections::BTreeMap;

use l2_formats::Palette;
use l2_view::sheet::Sheet;
#[cfg(test)]
use l2_view::Canvas;

pub use eng::Eng;
pub use font::Font;

pub const SHEETS: &[&str] = &[
    "Gateway.pl8",
    WINDOW_SHEET,
    "Custom.pl8",
    "Skirmish.pl8",
    "Skircust.pl8",
    "Misc_sel.pl8",
    // g_miscCtySheet on setup pages 11-13: FUN_00498DCB (00490000.c:3999).
    "Misc_ske.PL8",
    // g_systemSheet on the front end: FUN_00497A34's `Res_LoadButtons(0)` (00490000.c:3262).
    "System2.pl8",
    "Merchant.pl8",
    "Mercgrid.pl8",
    "Icontrad.pl8",
    "Armoury.pl8",
    "Arm_grid.pl8",
    "Arm_it_r.pl8",
    "Arm_it_y.pl8",
    "Arm_it_k.pl8",
    "Arm_it_p.pl8",
    "Arm_it_b.pl8",
    // 0x0D, one per weapon type: a 24-frame 100 x 100 animation of the weapon
    // being made. `Armoury_LoadScreen` reads exactly one of them, chosen by
    // `DAT_00553F20`, the rack the player clicked.
    "Arm_cros.pl8",
    "Arm_mace.pl8",
    "Arm_swor.pl8",
    "Arm_pike.pl8",
    "Arm_bow.pl8",
    "Arm_mail.pl8",
    // `FUN_004AABD8` picks it by the local player's shield colour and the
    // weapon just assigned, at the moment the walk starts — which is a read
    // during a click, and this list is eager because a lazy cache would need
    // interior mutability on a path `draw` may only see through `&`. What that
    // costs is the read: `Sheet` decodes lazily, so a colour
    // never turned into pixels.
    "Armtorch.pl8",
    "Trp_xb_r.pl8",
    "Trp_ma_r.pl8",
    "Trp_sw_r.pl8",
    "Trp_pi_r.pl8",
    "Trp_ar_r.pl8",
    "Trp_kn_r.pl8",
    "Trp_xb_y.pl8",
    "Trp_ma_y.pl8",
    "Trp_sw_y.pl8",
    "Trp_pi_y.pl8",
    "Trp_ar_y.pl8",
    "Trp_kn_y.pl8",
    "Trp_xb_k.pl8",
    "Trp_ma_k.pl8",
    "Trp_sw_k.pl8",
    "Trp_pi_k.pl8",
    "Trp_ar_k.pl8",
    "Trp_kn_k.pl8",
    "Trp_xb_p.pl8",
    "Trp_ma_p.pl8",
    "Trp_sw_p.pl8",
    "Trp_pi_p.pl8",
    "Trp_ar_p.pl8",
    "Trp_kn_p.pl8",
    "Trp_xb_b.pl8",
    "Trp_ma_b.pl8",
    "Trp_sw_b.pl8",
    "Trp_pi_b.pl8",
    "Trp_ar_b.pl8",
    "Trp_kn_b.pl8",
    FACES,
    "Cas_back.pl8",
    "Caspics.pl8",
    "Cas_bits.pl8",
    "Score1.pl8",
    // `Screen_BattleMasterRank` (`0x00421D09`)
    "Score2.pl8",
    "Grtnoble.pl8",
    "Flags.pl8",
    "Sgeplans.pl8",
    "Icon_tmp.pl8",
    // 0x0F job 8 — the blacksmith page. `Panel_JobBlacksmith` (`0x00413155`)
    // `File_ReadChunk`s both into the same scratch buffer, one after the other,
// so the forge fire is drawn out of whatever the *second* read
    // left there. `Smithy.pl8` is one frame of 480 x 400; `Hearth.pl8` is 17 —
    // eleven 69 x 52 fire frames and six hearths, one per weapon.
    "Smithy.pl8",
    // Ui_HistoryGraph 0x004156A7: File_ReadChunk("graphs.pl8", ...)
    "Graphs.pl8",
    "Hearth.pl8",
    "Iconvill.pl8",
];

pub const PALETTES: &[&str] = &[
    "Gateway.256",
    "Custom.256",
    "Skirmish.256",
    "Misc_sel.256",
    "Merchant.256",
    "Armoury.256",
    "Cas_back.256",
    "Score1.256",
    // `Screen_BattleMasterRank` (`0x00421D09`)
    "Score2.256",
    "Grtnoble.256",
    // 0x29 … 0x2B, the battlefield. Not a painter's own read: `Res_LoadStatic`
    // (`0x00499859`) preloads it into `0x00568EE0` as record 2 of
    // `g_preloadTable`, and `Screen_DrawBattlefield` (`0x004233F7`) sets it
    // with `Palette_Set(0x568EE0)`. **It was missing from this list** while
    // `BattlefieldScreen::palette` named it, so the lookup failed and the
    // presenter drew a battle in `base01.256` — *"blue grainy madness"*.
    "T32_bat1.256",
    // And the siege arm, `Palette_Set(0x5675A0)` = `t32_stn1.256`, record 1 of
    // the same table. This list said it was NOT PORTED because it *"belongs
    // with `t32_stn1.pl8`"* and we drew every battle from `T32_bat1.pl8` — but
    // the palette colours the whole screen, not only the tiles, so withholding
    // it painted a siege's walls, men, banners and panel in the field's
    // colours (C200). C201 then gave the siege its own tiles, so the two now
    // arrive together. **Both castle families use this one palette**: there is
    // no `t32_wod1.256` in the install or in that table, and it serves
    // `t32_stn1.pl8` and `t32_wod1.pl8` alike — see `l2_view::scene::Ground`.
    "T32_stn1.256",
];

/// `s_battles_eng_004D4CD0`, the one file `FUN_0042AA90` opens.
pub const BATTLES_FILE: &str = "BATTLES.ENG";

/// The three `Troops_Load` chooses between, `s_troops_eng_004D4CE8` and its
/// two neighbours.
pub const TROOPS_FILES: &[&str] = &["TROOPS.ENG", "TROOPS2.ENG", "TROOPS3.ENG"];

/// `Files_Enumerate`'s table is a hundred names of `0x41` bytes at
/// `0x004E8790` and the loop `break`s at 99 (`004a0000.c:6552`).
pub const SKIRMISH_FILE_MAX: usize = 100;

pub struct ShellAssets {
    pub eng: Option<Eng>,
    /// `BATTLES.ENG`, as `FUN_0042AA90` (`0x0042AA90`) leaves it in
    /// `DAT_0051FD50`. Empty when the file is absent, which is what that
    /// function's `len == 0` arm produces.
    pub battles: l2_formats::Battles,
    /// `g_troopsTable` for each of the three files `Troops_Load`
    /// (`0x0042AC0C`) can open — the pick is
    /// [`l2_formats::troops::file_for`], so all three are parsed once here
    /// and the swap arm chooses between them.
    troops: BTreeMap<String, l2_formats::Troops>,
    /// `DAT_004E8790`, what `Files_Enumerate` (`0x004AECF0`) finds for the
    /// `.skr` picker: lower-cased by `FUN_00401246`, extension kept, and
    /// **at most a hundred** — the loop breaks at 99 and reports nothing.
    pub skirmish_files: Vec<String>,
    /// Those files' bytes. The original re-reads `DAT_0053F5FC` from the
    /// working directory on every pick (`FUN_0042D4AA`, `Skr_ReadMap`); we
    /// have no handle on the `Vfs` after loading, so the files are kept. A
    /// shipped install has one, `USER.SKR`, 133,748 bytes.
    skirmish_skr: BTreeMap<String, Vec<u8>>,
    pub body: Option<Font>,
    pub heading: Option<Font>,
    pub small: Option<Font>,
    pub eight: Option<Font>,
    pub ten: Option<Font>,
    sheets: BTreeMap<String, Sheet>,
    palettes: BTreeMap<String, Palette>,
    merchant_grid: Vec<u8>,
    armoury_grid: Vec<u8>,
}

/// `File_ReadChunk("mercgrid.pl8", &g_villageGrid, 0x12D8, 0)` reads the file
/// whole — 4,824 bytes, which is these 4,800 cells plus a 24-byte `.pl8`
/// header — and `FUN_004357A6` then indexes it as
/// `grid[(x >> 3) + (y >> 3) * 0x50]`. It shares its buffer with the village's
/// own drop grid (`vill_gd8.pl8`, 45 x 40, 1,824 bytes) and with the armoury's
/// (`arm_grid.pl8`, also 4,824), so the buffer is named for the
/// village and read by three unrelated screens.
pub const MERCHANT_GRID_COLS: usize = 80;
pub const MERCHANT_GRID_ROWS: usize = 60;
pub const MERCHANT_GRID_CELL: i32 = 8;
pub const MERCHANT_GRID_LEN: usize = MERCHANT_GRID_COLS * MERCHANT_GRID_ROWS;
pub const GRID_HEADER: usize = 24;

impl ShellAssets {
}
/// The border set of `FUN_004093E0`, whose body is `Ui_DrawBoxBorder(1, …)` then
/// `Ui_DrawBoxInterior` inset a cell. `Ui_DrawBox` (`0x00409397`) is set 0. **[V]**
pub const BOX_SET: usize = 1;

/// `FUN_004B414A`'s width unit: `g_spriteWidth` iterations of four dwords a row. **[V]**
pub const FILL_CELL: i32 = 16;

/// `FUN_00409346` takes the front end's and the conquest scroll's window out of it, and
/// `FUN_0041F1DD` page 4's five shields, frames 0xCD, 0xCF, … 0xD5. **[V]**
pub const WINDOW_SHEET: &str = "Panels2.pl8";
/// The stone's rim on a [`WINDOW_SHEET`] box: its outer ring of 16-pixel cells.
pub const RIM: i32 = 16;

/// The portraits: `lord * 3 - 3`, 12 for a human.
pub const FACES: &str = "Faces.pl8";

#[derive(Clone, Copy)]
pub struct Pen<'a> {
    pub assets: &'a ShellAssets,
    pub ink: &'a l2_view::Ink,
    pub chrome: Option<&'a l2_view::chrome::Chrome>,
    /// `Ui_DrawText`'s two shadow colours — [`font::SHADOW`] on most screens,
    /// [`font::SHADOW_GATEWAY`] on the setup and conquest pages — or `None`
    /// for flat text, which is `DAT_005AEA40 != 0`.
    pub shadow: Option<(u8, u8)>,
    /// `DAT_0058FE2C`: the colour `A` … `Z` are drawn in instead of the
    /// caller's. Always 1 where the original sets it.
    pub caps: Option<u8>,
}

/// **Four pixels of trailing space after every string**, and it is the last
/// statement of `Ui_DrawText` (`0x00402637`): `g_penAdvance = g_penAdvance + 4;`.
///
/// It is the gap between the two halves of every sentence the original builds
/// out of pieces — *"Raising an army in"* and the county's name, a number and
/// its noun — and none of `L2.eng`'s strings carries a trailing space of its
/// own, so without it the two halves touch. `[V]`
pub const TRAILING: i32 = 4;

/// **`L2.eng` group 8 is the noun table**, and `Ui_DrawCount`'s second argument
/// is an index into it. Seventy-four strings in singular/plural pairs; [`noun`] names them.
pub const COUNT_NOUN_GROUP: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Body,
    Heading,
    Eight,
    /// `Fntl2_9.pl8`, `g_fontSmall` 0x005C9A90; #276.
    Small,
    /// `Font_10.pl8`, `&g_font10`. All nine call sites in the image are inside the jobs
    /// plate's eight row painters, and each of those sets `g_dropShadow = 1` on entry with
    /// `DAT_005AEA40` already clear, so [`Pen::text_in`] draws it dropped
    /// ([`font::DROP_SHADOW_COLOUR`]). **[V]**
    Ten,
}

/// `L2.eng` group 26, `Ui_DrawYear`'s era: index 0 *"BC"*, index 1 *"AD"*.
pub const YEAR_GROUP: usize = 26;
pub const YEAR_BC: usize = 0;
pub const YEAR_AD: usize = 1;

/// `L2.eng` group 100, the county names, twenty per scenario:
/// `Eng_DrawString(100, g_scenarioIndex * 0x14 + g_selectedCounty, …)` (`00410000.c:412`).
pub const COUNTY_NAME_GROUP: usize = 100;
pub const COUNTY_NAME_STRIDE: usize = 0x14;
pub type Transcription = [(u16, &'static [&'static str])];

pub fn transcribed(table: &Transcription, group: u16, index: usize) -> &'static str {
    let strings = table.iter().find(|(g, _)| *g == group).map_or(&[][..], |&(_, s)| s);
    strings.get(index).copied().unwrap_or("")
}

/// `L2.eng` group 7 — index 0 *"No player"*, 1 … 4 the AI lords' titles. **[V]**
pub const LORD_TITLE_GROUP: usize = 7;

/// `Realms_AssignLords` (`0x0049CAAA`): `Eng_Seek(7, lord)`, sixteen bytes copied. **[V]**
/// The clamp to 4 is ours **[D]**: group 7 has five strings.
pub fn lord_title(shell: &ShellAssets, lord: u8) -> String {
    shell.text(LORD_TITLE_GROUP, (lord as usize).min(4)).chars().take(0x10).collect()
}

/// `L2.eng` group 11 — the front end's own strings, from index 0 *"Lords of the Realm 2"* to
/// index 49. **[V]**
pub const FRONT_END_GROUP: usize = 11;
/// `L2.eng` group 101 — the sixty map names `g_scenarioIndex` indexes. **[V]**
pub const MAP_NAME_GROUP: usize = 101;

/// `L2.eng` group 16 — index 0 *"No mercenaries in the army."*, then the twelve
/// nationalities by band id. **[V]**
pub const NATIONALITY_GROUP: usize = 16;
/// `L2.eng` group 18 — *"Yes"*, *"No"*, *"Cancel"*. **[V]**
pub const YES_NO_GROUP: usize = 18;
/// `L2.eng` group 22 — the seven fertility phrases, index `(fertility + 100) / 29`.
pub const FERTILITY_GROUP: usize = 22;
/// `L2.eng` group 71 — castle selection and status; the first argument of all six
/// `Eng_DrawString` sites in `Screen_CastleBuildPanel`.
pub const CASTLE_GROUP: usize = 71;
/// `L2.eng` group 77 — the grain, herd and reclamation report's words; `0x14` … `0x1A`
/// end the event letters.
pub const REPORT_GROUP: usize = 77;

/// `Ui_DrawCount`'s lead, which it does not take from its caller: always
/// `'@'`, the blank sign column. `0x0041AB67`. **[V]**
pub const COUNT_LEAD: char = '@';

/// `Ui_DrawCount`'s suffix: `&DAT_004D41F4`, a NUL, so the empty string. Read
/// out of the shipped `Lords2.exe` at file offset `0xD23F4`. **[V]**
pub const COUNT_SUFFIX: &str = "";

/// **`|value| == 1`, not `value == 1`**, and this is a free function so that
/// the rule can be asserted without a canvas, a font or an install. It is the
/// exact ladder at `0x0041AB67`:
///
/// Three arms where two would do, because **minus one is singular**. We had
/// only the first, so `-1` drew the plural — *"−1 Sacks."* where the original
/// writes *"−1 Sack."* It is reachable: the trade screen's quantity is signed,
/// and the map information panel draws
/// `Ui_DrawCount(-g_counties[c].field_0x24C, 2, ...)` with the sign negated at
/// the call site. Found by the draw-call audit reading the *primitive* rather
/// than the screens that call it, which is the argument for auditing the leaves
/// — `docs/draws.md` §7. **[V]**
pub fn count_noun(value: i32, noun: usize) -> usize {
    if value == 1 || value == -1 {
        noun
    } else {
        noun + 1
    }
}

/// `Ui_DrawUnitNoun` (`0x0041AC3E`): singular at 1 alone, where [`count_noun`] takes -1 too. **[V]**
pub fn unit_noun(value: i32, noun: usize) -> usize {
    noun + usize::from(value != 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sheet_and_palette_name_is_unique_once_folded() {
        let mut seen: Vec<String> = SHEETS.iter().map(|n| key(n)).collect();
        seen.sort();
        let before = seen.len();
        seen.dedup();
        assert_eq!(seen.len(), before, "two SHEETS entries fold to the same key");
        let mut seen: Vec<String> = PALETTES.iter().map(|n| key(n)).collect();
        seen.sort();
        let before = seen.len();
        seen.dedup();
        assert_eq!(seen.len(), before);
    }

    #[test]
    fn the_rank_sheets_palette_is_one_the_shell_loads() {
        let name = crate::screen::ScreenId::Rank.build().palette().expect("the rank sheet names a palette");
        assert!(PALETTES.iter().any(|p| key(p) == key(name)), "{name} is named by the rank sheet and loaded by nobody");
    }

    /// The loop walks `Ground::ALL`, so a
    /// ground added later cannot bring a palette nobody loads: that is C201's
    /// form, kept over C200's two-name list.
    #[test]
    fn the_battlefields_palette_is_one_the_shell_loads() {
        let name = crate::screen::ScreenId::Battlefield.build().palette();
        let name = name.expect("the battlefield names a palette of its own");
        assert_eq!(name, l2_view::scene::TILE_PALETTE, "a fresh screen is a field battle");
        assert!(
            PALETTES.iter().any(|p| key(p) == key(name)),
            "{name} is named by the battlefield and loaded by nobody"
        );
        for g in l2_view::scene::Ground::ALL {
            assert!(
                PALETTES.iter().any(|p| key(p) == key(g.palette())),
                "{g:?}'s palette {} is named by the battlefield and loaded by nobody",
                g.palette()
            );
        }
    }

    #[test]
    fn an_empty_shell_answers_everything_without_panicking() {
        let a = ShellAssets::empty();
        assert!(!a.has_artwork());
        assert_eq!(a.text(11, 0), "");
        assert!(a.sheet("Gateway.pl8").is_none());
        assert!(a.palette("Gateway.256").is_none());
        let mut c = Canvas::screen();
        assert!(!background(&mut c, &a, "Gateway.pl8"));
        assert_eq!(c.count(0), 640 * 480, "and it drew nothing at all");
    }

    /// Ablated by deleting the `small` arm of `missing_fonts`: the list comes
    /// back with two names and this goes red naming the third. Verified.
    #[test]
    fn a_bare_shell_names_every_font_it_could_not_load() {
        let missing = ShellAssets::empty().missing_fonts();
        assert_eq!(
            missing,
            vec![font::BODY, font::HEADING, font::SMALL, font::EIGHT, font::TEN],
            "every face a Pen or a painter falls back from has to be in this list"
        );
    }

    #[test]
    fn the_recess_lights_its_top_and_right_and_shades_its_bottom_and_left() {
        let mut c = Canvas::new(20, 10);
        button_recess(&mut c, 2, 2, 10, 6);
        assert_eq!(c.at(2, 2), 0x28, "the top-left corner belongs to the left edge");
        assert_eq!(c.at(6, 2), 0x35, "top");
        assert_eq!(c.at(11, 4), 0x35, "right");
        assert_eq!(c.at(6, 7), 0x28, "bottom");
        assert_eq!(c.at(2, 4), 0x28, "left");
        assert_eq!(c.at(6, 4), 0, "and the middle is left alone");
    }
}

