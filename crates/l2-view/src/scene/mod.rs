//! The geometry is the original's, taken from the arguments
//! `Battle_LoadAssets` (`0x004987B7`) passes to the tile renderer's setup
//! (`0x004BC020`):
//!
//! ```text
//! FUN_004bc020(tileset, tileset2, &g_battlefield, 0x50, 0x50, 8, 0, 0x18, 0xf, 0xe, 0x20)
//!                                                  80    80   8  0    24   15   14    32
//! ```
//!
//! **[V]** a 15 x 14 viewport of 32-pixel tiles, pinned at screen `(0, 24)`,
//! over an 80 x 80 map of 8-byte cells. The renderer that consumes it
//! (`0x004BCBDC`) steps the destination by `0x20` per tile in both axes, so the
//! battlefield is a **plain square grid seen from above** — not isometric.
//!
//! Figures are drawn between the two terrain passes, sorted by map y ascending
//! (`0x004BDA92`), which makes a man lower on the field overlap one behind him.
//!
//! **[V]**
//!
//! * **Where a walking man is.** `BattleMan_Step` (`0x0048F1DD`) *enters* the
//!   next cell before it walks — see [`drawn_cell`] — so the picture trails him
//!   behind the cell he is in. Ours drew the trail behind the cell he was
//!   leaving, and a player saw every man *"reset on their square once as they
//!   move"*.
//!
//! * **The clip.** `FUN_004BC020` also stores the viewport as the rectangle
//!   every battle sprite is clipped to — [`FIELD_CLIP`]. Ours blitted men
//! unclipped into the menu bar, the right column and the strip under the
//!   field, where nothing repaints them: the *"ghosting"*.

mod arches;
mod engine_parts;
mod render;
pub use arches::draw_arches;
pub use engine_parts::engine_at;
pub use render::*;
mod wide;
pub use wide::*;

use l2_formats::Palette;
#[cfg(test)]
use l2_sim::runner::BattleRunner;
use l2_sim::terrain::DIM;
use l2_sim::{Troop, SIDE_A};

use crate::canvas::Clip;
use crate::engines;
use crate::figures::{self, Colour};
use crate::missiles;
use crate::sheet::Sheet;

/// `Battle_LoadAssets` (`0x004987B7`) hands the tile renderer
/// `FUN_004BC020(…, 0x50, 0x50, 8, 0, 0x18, 0xF, 0xE, 0x20)`: an 80 × 80 array
/// of 8-byte cells, origin `(0, 24)`, **15 × 14 tiles of 32 pixels**. **[V]**
pub const TILE: i32 = 32;
pub const VIEW_COLS: usize = 15;
pub const VIEW_ROWS: usize = 14;
pub const ORIGIN_X: i32 = 0;
pub const ORIGIN_Y: i32 = 24;

/// `FUN_004BC020` (`0x004BC020`) stores it beside the geometry —
/// `DAT_004E6564 = param_7`, `DAT_004E5D54 = param_9 * param_11 + param_7`,
/// `DAT_004E5D48 = param_8`, `DAT_004E5D6C = param_10 * param_11 + param_8` —
/// which for the battle's arguments is `x 0 … 480`, `y 24 … 472`. And
/// `BattleFigure_Draw` (`0x004BDC31`), the horse under a knight
/// (`FUN_004BE4DF`) and the tile renderer's overlay blit all call
/// `Clip_Horizontal(DAT_004E6564, DAT_004E5D54)` and
/// `Clip_Vertical(DAT_004E5D48, DAT_004E5D6C)` before they blit. **[V]**
///
/// A man in the top row is drawn sixteen pixels above his cell, and one a cell
/// outside the view is still collected (`FUN_004BD938`), so without this the
/// menu bar, the right column and the bottom strip took his pixels — and
/// nothing on the battlefield screen repaints any of those.
pub const FIELD_CLIP: Clip = Clip::new(
    ORIGIN_X,
    ORIGIN_Y,
    ORIGIN_X + VIEW_COLS as i32 * TILE,
    ORIGIN_Y + VIEW_ROWS as i32 * TILE,
);

pub const TILESET: &str = "T32_bat1.pl8";

/// **The two battle palettes**, records 2 and 1 of `g_preloadTable`
/// (`0x004D9F48`) — the filenames are the table's own bytes.
///
/// **Neither is `Battle_LoadAssets`'.** `Res_LoadStatic` (`0x00499859`)
/// preloads both at start-up, into `0x00568EE0` and `0x005675A0`, and
/// `Screen_DrawBattlefield` (`0x004233F7`) ends every repaint with
/// `if (g_battleIsSiege == 0) Palette_Set(0x568ee0); else
/// Palette_Set(0x5675a0);`. **[V]**
///
/// C200 loaded the siege one over the *field* tileset, because `T32_stn1.pl8`
/// was not ported — the original's colour over the wrong tiles, which still
/// measured better than a whole siege in the field's colours. **C201 ported
/// the tiles**, so the pairing is no longer a compromise: a siege is drawn
/// from its castle's own sheets in its own palette. One palette serves both
/// castle families; See [`Ground`].
pub const TILE_PALETTE: &str = "T32_bat1.256";
pub const SIEGE_PALETTE: &str = "T32_stn1.256";

/// **Which ground a battle is fought on, and therefore which sheets and which
/// palette** — `Battle_LoadAssets` (`0x004987B7`), slots 0/1 and 0x0B/0x0C of
/// the battle asset table at `0x004DA550`:
///
/// ```c
/// if (slot < 2) {                                  /* the 32-pixel tiles */
///   if (g_battleIsSiege == 0)      { if (slot == 1) continue; entry = 0;   }
///   else if (DAT_0057C910 == 0)    { entry = slot == 1 ? 5 : 4;            }
///   else                           { entry = slot == 1 ? 3 : 2;            }
/// }
/// ```
///
/// and the same ladder again at slots `0x0B`/`0x0C` with entries
/// `0x0B / 0x0D,0x0E / 0x0F,0x10` for the overview panel. The table's entries
/// 0…5 are `t32_bat1, t32_bat2, t32_stn1, t32_stn2, t32_wod1, t32_wod2` and
/// `0x0B`…`0x10` the matching `t2_*`. **[V]** — read out of `Lords2.exe`.
///
/// `DAT_0057C910` is `(uint)(1 < g_castleLevel)` in the campaign (`Siege_LaunchAssault`
/// `0x004A8AAB`) and `DAT_004D4B58[row]` in a skirmish. Campaign **levels 0 and 1 are the wooden sheets and 2, 3 and 4 the
/// stone ones**. `FUN_00498DCB`, the skirmish loader, picks the same two
/// families from `DAT_0057C96C`, its copy of the same flag. **[V]**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    /// `t32_bat1.pl8`. Slot 1 is skipped: `t32_bat2.pl8`'s size in the table is
    /// **0** and the install does not ship the file. **[V]**
    Field,
    Stone,
    Wood,
}

impl Ground {
    pub const ALL: [Ground; 3] = [Ground::Field, Ground::Stone, Ground::Wood];

    /// `g_battleIsSiege` and `DAT_0057C910`, as the loader reads them.
    pub fn for_battle(stone_castle: Option<bool>) -> Ground {
        match stone_castle {
            None => Ground::Field,
            Some(true) => Ground::Stone,
            Some(false) => Ground::Wood,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Ground::Field => 0,
            Ground::Stone => 1,
            Ground::Wood => 2,
        }
    }

    pub fn tileset(self) -> &'static str {
        match self {
            Ground::Field => TILESET,
            Ground::Stone => "T32_stn1.pl8",
            Ground::Wood => "T32_wod1.pl8",
        }
    }

    /// `Siege_LowerDrawbridge` (`FUN_00496B9F`) clears the selector when it
    /// lays its patch, so that is the castle sheet.
    ///
    /// That split is the builder's, not a guess: `Battlefield_BuildCastle`'s
    /// three escape codes all write this sheet's selector —
    /// `FUN_0047E1DC` (`0xEF`, open ground) takes `rand & 0x0F`,
    /// `FUN_0047DCCE` (`0xEE`, moat) auto-tiles water out of the same 49-entry
    /// table `0x004D7610` a field battle uses, and `Wall_Collapse`
    /// (`FUN_0047DFE0`) auto-tiles rubble out of `0x004D7930` — while every
    /// cell taken straight from the raster keeps selector 0 and the castle
    /// sheet. **[V]**
    pub fn tileset2(self) -> Option<&'static str> {
        match self {
            Ground::Field => None,
            Ground::Stone => Some("T32_stn2.pl8"),
            Ground::Wood => Some("T32_wod2.pl8"),
        }
    }

    /// `Screen_DrawBattlefield` (`0x004233F7`): `Palette_Set(0x568EE0)` for a
    /// field battle and `Palette_Set(0x5675A0)` for a siege. **Both castle
    /// families use `t32_stn1.256`** — in the
    /// preload table or in the install. **[V]**
    pub fn palette(self) -> &'static str {
        match self {
            Ground::Field => TILE_PALETTE,
            Ground::Stone | Ground::Wood => "T32_stn1.256",
        }
    }

    pub fn overview_tileset(self) -> &'static str {
        match self {
            Ground::Field => OVERVIEW_TILESET,
            Ground::Stone => "T2_stn1.pl8",
            Ground::Wood => "T2_wod1.pl8",
        }
    }

    pub fn overview_tileset2(self) -> Option<&'static str> {
        match self {
            Ground::Field => None,
            Ground::Stone => Some("T2_stn2.pl8"),
            Ground::Wood => Some("T2_wod2.pl8"),
        }
    }

    /// `FUN_00498DCB` (`0x00498DCB`, `00490000.c:4031-4044`): the pair the skirmish page's
    /// overview is drawn from, in `skirmish.256`. A field loads `t2xbat1` into both slots. **[V]**
    pub fn setup_overview_tilesets(self) -> [&'static str; 2] {
        match self {
            Ground::Field => ["T2xbat1.pl8", "T2xbat1.pl8"],
            Ground::Stone => ["T2xstn1.pl8", "T2xstn2.pl8"],
            Ground::Wood => ["T2xwod1.pl8", "T2xwod2.pl8"],
        }
    }
}

/// **The overview panel's two sheets.** `Battle_LoadAssets` (`0x004987B7`)
/// registers them with
///
/// ```text
/// FUN_004BC107(DAT_0053F044, DAT_0056D680, DAT_0056D5A0, 0x1E0, 0x18, 2)
///              t2_bat1.pl8   t2_bat2.pl8   t2_spri.pl8   480    24    mode
/// ```
///
/// and the three buffers are entries `0x0B`, `0x0C` and `0x11` of the battle
/// asset table at `0x004DA550` — `t2_bat1.pl8`, `t2_bat2.pl8`, `t2_spri.pl8`
/// for a field battle, `t2_stn1`/`t2_stn2` or `t2_wod1`/`t2_wod2` in place of
/// the first two for a siege. **[V]** from the table's bytes and the loader's
/// `local_10 → local_18` ladder.
///
/// **The second sheet is never drawn in a field battle.** `t2_bat2.pl8`'s size
/// in that table is `0`, the file is not in the install, and the loader's
/// non-siege arm jumps over its slot entirely; `FUN_004BC51A` reaches it only
/// when a cell's flag byte has `flags & 0x1C == 4`. So the field's raster is
/// `t2_bat1.pl8` alone. **[V]**
pub const OVERVIEW_TILESET: &str = "T2_bat1.pl8";
pub const OVERVIEW_SPRITES: &str = "T2_spri.pl8";

/// Two pixels a cell, at `(0x1E0, 0x18)` — `FUN_004BC51A`'s
/// `g_drawY = row * 2 + _DAT_004E5D60`, `g_drawX = DAT_004E5D68` then `+= 2`
/// a column. 80 × 80 cells makes a 160 × 160 raster, which ends exactly where
/// `Screen_DrawBattlefield` puts `Misc_bat.pl8` frame 0, at `(0x1E0, 0xB8)`.
///
/// **[V]**
pub const OVERVIEW_ORIGIN_X: i32 = 0x1E0;
pub const OVERVIEW_ORIGIN_Y: i32 = 0x18;
/// `FUN_00498DCB` (`0x00498DCB`, `00490000.c:4046`): `Overview_SetSheets(…, 0x1D2, 0xB, 2)`. **[V]**
pub const SETUP_OVERVIEW_ORIGIN: (i32, i32) = (0x1D2, 0x0B);
pub const OVERVIEW_SCALE: i32 = 2;
pub const OVERVIEW_SIDE: usize = DIM * OVERVIEW_SCALE as usize;

/// **Four rows a frame** — `Battle_Frame` (`0x004B99C0`) calls
/// `FUN_004BC1D1(4)` once a frame while `g_battlePhase == 2` and the screen is
/// `0x28 … 0x2A`, and `FUN_004BC1D1` advances a row cursor by its argument,
/// wraps it to zero at `DAT_004E6570 − n` (the map's 80 rows), and paints
/// `FUN_004BC51A(cursor, n)`. A full sweep of the panel therefore takes
/// **20 frames**. **[V]**
pub const OVERVIEW_ROWS_PER_FRAME: usize = 4;

pub struct OverviewSheets {
    /// `t2_bat1.pl8`: 252 frames of 2 × 2, one for each of `T32_bat1.pl8`'s 252
    /// 32 × 32 tiles, so a cell's `gfx` byte indexes both. **[V]** from the two
    /// files' headers.
    pub tiles: Sheet,
    /// The second 2 × 2 sheet, `t2_stn2` / `t2_wod2`, reached by the same cell
    /// selector the 32-pixel renderer uses — `FUN_004BC51A` takes it when
    /// `cell[+2] & 0x1C == 4`. `None` for a field battle, whose slot is empty.
    ///
    /// **[V]**
    pub tiles2: Option<Sheet>,
    /// `t2_spri.pl8`: seven frames of 2 × 2. Frame 0 is the chequer
    /// `FUN_004BC51A` draws on an empty cell of column 0 or of the view's edge (C192); frames 1 … 6 are
    /// flat colours, indexed by the owning realm's `shieldIndex` — or 6 for the
    /// neutral owner. **[V]**
    pub men: Sheet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Camera {
    pub x: usize,
    pub y: usize,
    /// C300: the original window's place in a wider field; `NONE` at 640.
    pub wide: Wide,
}

impl Camera {
    pub fn clamped(x: i32, y: i32) -> Self {
        Wide::NONE.camera(x, y)
    }

    pub fn centred_on(x: usize, y: usize) -> Self {
        Camera::clamped(x as i32 - VIEW_COLS as i32 / 2, y as i32 - VIEW_ROWS as i32 / 2)
    }
}

pub struct GroundArt {
    pub palette: Palette,
    pub tiles: Sheet,
    pub tiles2: Option<Sheet>,
    pub overview: Option<OverviewSheets>,
    /// [`Ground::setup_overview_tilesets`].
    pub setup_overview: Option<OverviewSheets>,
}

pub struct BattleAssets {
    grounds: [Option<GroundArt>; 3],
    /// Indexed by `Colour` (a2w_ … a2b_); `sides` picks side 4's and side 0's.
    banks: Vec<Vec<Option<Sheet>>>,
    sides: std::cell::Cell<[Colour; 2]>,
    bow_by_arrow: std::cell::Cell<bool>,
    horse: Option<Sheet>,
    /// These three are on `BattleAssets` and not on [`GroundArt`] because they
    /// do not move with the ground: slots `0x12`…`0x1F` of the asset table are
    /// the same whichever way `g_battleIsSiege` falls. The overview sheets
    /// *do* move, and live on [`GroundArt`] — C201.
    missiles: Option<Sheet>,
    /// `Engine.pl8` — troop types 7 … 10, **colourless**: `FUN_00480F8B`
    /// hands all four the same buffer in both banks. [`crate::engines`].
    engine: Option<Sheet>,
    catarm: [Option<Sheet>; 2],
}

const SPRITE_TROOPS: [Troop; 7] = [
    Troop::Peasants,
    Troop::Crossbowmen,
    Troop::Macemen,
    Troop::Swordsmen,
    Troop::Pikemen,
    Troop::Archers,
    Troop::Knights,
];

impl BattleAssets {
    pub fn load<F>(mut read: F, side4: Colour, side0: Colour) -> Result<Self, String>
    where
        F: FnMut(&str) -> Result<Vec<u8>, String>,
    {
        let mut grounds: [Option<GroundArt>; 3] = [None, None, None];
        for g in Ground::ALL {
            let palette = match read(g.palette()).and_then(|b| {
                Palette::from_bytes(&b).map_err(|e| format!("{}: {e}", g.palette()))
            }) {
                Ok(p) => p,
                Err(e) if g == Ground::Field => return Err(e),
                Err(_) => continue,
            };
            let tiles = match read(g.tileset())
                .and_then(|b| Sheet::new(b).map_err(|e| format!("{}: {e}", g.tileset())))
            {
                Ok(s) => s,
                Err(e) if g == Ground::Field => return Err(e),
                Err(_) => continue,
            };
            let mut opt = |name: &str| read(name).ok().and_then(|b| Sheet::new(b).ok());
            let tiles2 = g.tileset2().and_then(&mut opt);
            let over_tiles = opt(g.overview_tileset());
            let over_two = g.overview_tileset2().and_then(&mut opt);
            let men = opt(OVERVIEW_SPRITES);
            let overview = match (over_tiles, men) {
                (Some(tiles), Some(men)) => {
                    Some(OverviewSheets { tiles, tiles2: over_two, men })
                }
                _ => None,
            };
            let [one, two] = g.setup_overview_tilesets();
            let setup_overview = match (opt(one), opt(two), opt(OVERVIEW_SPRITES)) {
                (Some(tiles), tiles2 @ Some(_), Some(men)) => {
                    Some(OverviewSheets { tiles, tiles2, men })
                }
                _ => None,
            };
            grounds[g.index()] = Some(GroundArt { palette, tiles, tiles2, overview, setup_overview });
        }

        let mut load_side = |colour: Colour| -> Result<Vec<Option<Sheet>>, String> {
            let mut out: Vec<Option<Sheet>> = (0..11).map(|_| None).collect();
            for troop in SPRITE_TROOPS {
                let Some(name) = figures::sprite_file(colour, troop) else { continue };
                let bytes = read(&name)?;
                out[troop.index()] = Some(Sheet::new(bytes).map_err(|e| format!("{name}: {e}"))?);
            }
            Ok(out)
        };
        let mut banks = Vec::with_capacity(Colour::ALL.len());
        for c in Colour::ALL {
            match load_side(c) {
                Ok(bank) => banks.push(bank),
                Err(e) if c == side4 || c == side0 => return Err(e),
                Err(_) => banks.push((0..11).map(|_| None).collect()),
            }
        }
        let horse = read(figures::HORSE_FILE).ok().and_then(|b| Sheet::new(b).ok());
        let mut sheet = |name: &str| read(name).ok().and_then(|b| Sheet::new(b).ok());
        let missiles = sheet(missiles::MISSILE_SHEET);
        let engine = sheet(engines::ENGINE_SHEET);
        let catarm = [sheet(engines::ARM_SHEETS[0]), sheet(engines::ARM_SHEETS[1])];

        Ok(BattleAssets { grounds, banks, sides: std::cell::Cell::new([side4, side0]), bow_by_arrow: std::cell::Cell::new(false), horse, missiles, engine, catarm })
    }

    pub fn ground(&self, g: Ground) -> &GroundArt {
        self.grounds[g.index()]
            .as_ref()
            .or(self.grounds[Ground::Field.index()].as_ref())
            .expect("the field ground is required by BattleAssets::load")
    }

    pub fn has_ground(&self, g: Ground) -> bool {
        self.grounds[g.index()].is_some()
    }

    pub fn palette(&self) -> &Palette {
        &self.ground(Ground::Field).palette
    }

    pub fn tiles(&self) -> &Sheet {
        &self.ground(Ground::Field).tiles
    }

    pub fn missiles(&self) -> Option<&Sheet> {
        self.missiles.as_ref()
    }

    /// `FUN_004987B7` (`0x004987B7`): table slot `shield * 7 + 0x12 + troop`, side 4 from
    /// `g_units[g_battleArmyA].shield`, side 0 from `g_battleArmyB`'s. [V]
    pub fn set_sides(&self, side4: Colour, side0: Colour) {
        self.sides.set([side4, side0]);
    }

    /// B324: draw a shooting man by the arrow's facing rule, not the man's.
    pub fn set_bow_by_arrow(&self, on: bool) {
        self.bow_by_arrow.set(on);
    }

    pub fn sides(&self) -> [Colour; 2] {
        self.sides.get()
    }

    pub fn overview(&self) -> Option<&OverviewSheets> {
        self.ground(Ground::Field).overview.as_ref()
    }

    /// `FUN_00480F8B` (`0x00480F8B`): troop types 0 … 6 take the bank's
    /// colour sheet, **7 … 10 all take `engine.pl8` in both banks**, so a
    /// siege engine has no side colour and this does not consult `side`.
    fn sheet_for(&self, side: l2_sim::Side, troop: Troop) -> Option<&Sheet> {
        if troop.is_siege() {
            return self.engine.as_ref();
        }
        let [side4, side0] = self.sides.get();
        let colour = if side == SIDE_A { side0 } else { side4 };
        self.banks[colour as usize].get(troop.index()).and_then(|s| s.as_ref())
    }
}

/// * `Missile_Step` (`0x00492C8B`) — *"if (cell.elevation < 4) { cell.terrain++; if (0xF <
///   cell.terrain) Wall_Collapse(cell); }"*. A catapult shot chips the byte up
///   to 15.
///
/// * `BattleMan_StateFillMoat` (`0x00483FE1`) — *"if (cell.terrain <
///   g_moatFillSteps) { … cell.terrain++; } else { cell.terrain = 0;
///   Moat_Fill(cell); }"*. A shovelled load raises the same byte, 0 to 15.
///
/// `Battlefield_ClassifySurfaces` (`0x0047E230`) zeroes the byte at `0x0047E254`, so a
/// built castle draws none of this. **[V]**
///
/// **The elevation gate is the shot's own.** `Missile_Step` refuses to count a
/// hit on a rampart 4 or more high, and this refuses to draw damage on one —
/// the same `1 ..= 3`, from two unrelated functions. **[V]** on the formula
/// and the gate; `[I]` that "damage" is the right word for the picture.
///
/// A `.skr` field battlefield never reaches any of it: `elevation` is the one
/// cell byte `Battlefield_BuildFromSkr` never writes, which is also why the
/// field's empty slot-1 pointer is never dereferenced. **[V]**
pub const OVERLAY_BASE: usize = 0x8B;
pub const OVERLAY_CAP: usize = 0x9A;
pub const OVERLAY_ELEVATIONS: std::ops::RangeInclusive<u8> = 1..=3;

/// **The castle's banner** — `BattleBanner_Draw` (`FUN_004BD574`,
/// `0x004BD574`), the other arm of the overlap pass.
///
/// ```c
/// if (g_pulse80) DAT_004e5b18++;
/// if (DAT_004e5b18 < 0 || 7 < DAT_004e5b18) DAT_004e5b18 = 0;
/// DAT_005c9288 = (&DAT_0052f0b2)[g_battleArmyB * 0x1a4] * 8 + DAT_004e5b18 + 0x21;
/// blit(DAT_00566518 /* A2_miss.pl8 */, DAT_005c9288);
/// ```
///
/// `0x0052F0B2` is `g_units` (`0x0052F0B0`) `+0x02` — the shield, a copy of
/// realm `+0x0A` (`docs/armies.md`) — and `g_battleArmyB` is the **side-0**
/// army, the castle's garrison. So one castle flies one realm's colours, in an
/// eight-frame cycle off `g_pulse80`. **[V]** from the function's bytes; six
/// shields × 8 lands on `A2_miss.pl8`'s last frame, 80.
pub const BANNER_BASE: usize = 0x21;
pub const BANNER_PHASES: u8 = 8;

#[cfg(test)]
mod tests;

