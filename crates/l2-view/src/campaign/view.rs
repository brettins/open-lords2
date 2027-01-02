use super::*;
use super::assets::*;
use l2_formats::maps::MapSlot;
use crate::canvas::{Canvas, Clip, Tags};
use crate::fine::Ratio;

/// C469 `[D]` ours: the frame's row the map starts at, the column its east edge scrolls to and the column
/// it is drawn to, the side panel on top. `Map_DrawArmies` (`0x00408438`)'s clip is fixed: rows from 0x18, columns to 0x1DE [V].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Around {
    pub top: i32,
    pub east: i32,
    pub edge: i32,
}

impl Around {
    /// The 480 columns from y 24, drawn to [`PANEL_X`].
    pub const ORIGINAL: Around = Around { top: TOP_BAR_H, east: 480, edge: PANEL_X };

    const fn is_original(&self) -> bool {
        self.top == Self::ORIGINAL.top && self.east == Self::ORIGINAL.east && self.edge == Self::ORIGINAL.edge
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zoom {
    pub id: u8,
    pub set: usize,
    pub tile_w: i32,
    pub tile_h: i32,
    pub pitch: i32,
    pub half_pitch: i32,
    pub row_step: i32,
    pub cols: i32,
    pub rows: i32,
    pub view_x: i32,
    pub view_y: i32,
    pub scroll_step: i32,
    /// C422 `[D]` ours: this view's pixels to the frame's; [`Zoom::reduced`].
    pub ratio: Ratio,
    /// C469 `[D]` ours: what stands round this view; [`Zoom::around`].
    pub around: Around,
    /// C469: how many of `cols` lie right of the side panel's left edge, past what scrolls.
    pub spill: i32,
    /// `Gfx_LoadCountyMode` loads exactly these five, in this order, from
    /// consecutive `g_resourceTable` entries starting at
    /// `(zoom == 2 ? 0x20 : 0) + (season - 1) * 8`. This array **is** those
/// entries, read out of the table at `0x004DA050`
    /// the filenames on disk — which matters, because the far zoom's four rows
    /// are not four files. See [`SEASON_SUFFIX`].
    pub banks: [[&'static str; 5]; SEASONS],
    pub sprites: [&'static str; 2],
    pub flags: &'static str,
    /// `FUN_004071A0` adds this and blits the frame there with no further
    /// centring: the frame's `cx`/`cy` fields are atlas coordinates and the
    /// function never reads them.
    pub flag_at: (i32, i32),
    /// Ten pixels left and ten up of the banner at the near zoom, identical at
    /// the far one. `local_c` differs too — the banner marks a 48-pixel dirty
    /// square through `Gfx_MarkTile48` and the mercenary marks **nothing**,
    /// which is a repaint economy we do not have and do not need. **[V]**
    pub mercenary_at: (i32, i32),
    /// ```c
    /// if (units[garrison].besiegedBy != 0) {
    ///   if      (g_mapZoom == 0) FUN_00407f82(units[besieger].siegeSeasonsLeft, 8, -0x38);
    ///   else if (g_mapZoom == 2) FUN_00407f82(units[besieger].siegeSeasonsLeft, 2, -0x28);
    /// }
    /// ```
    ///
    /// **The far zoom's pair is dead and is kept anyway.** `FUN_00407F82`'s
    /// entire body is inside `if (g_mapZoom == 0)` — `83 3D 18CB5700 00` then
    /// `0F 84 05` / `E9 07 02` at `0x00407F8C`, read out of the shipped bytes —
    /// so the second call draws nothing at all and a besieged castle carries no
    /// mark at zoom 2. `docs/bugs.md`; the offset is recorded here so nobody
    /// re-derives it when asking why. **[V]**
    pub besieger_at: (i32, i32),
}

pub const NEAR: Zoom = Zoom {
    id: 0,
    set: 0,
    tile_w: 58,
    tile_h: 30,
    pitch: 60,
    half_pitch: 30,
    row_step: 15,
    cols: 8,
    rows: 30,
    view_x: 0,
    view_y: 9,
    scroll_step: 1,
    ratio: Ratio::ONE,
    around: Around::ORIGINAL,
    spill: 0,
    banks: [
        ["Base1a.pl8", "Mtns1a.pl8", "Roads1a.pl8", "Town1a.pl8", "Castle1a.pl8"],
        ["Base1b.pl8", "Mtns1b.pl8", "Roads1b.pl8", "Town1b.pl8", "Castle1b.pl8"],
        ["Base1c.pl8", "Mtns1c.pl8", "Roads1c.pl8", "Town1c.pl8", "Castle1c.pl8"],
        ["Base1d.pl8", "Mtns1d.pl8", "Roads1d.pl8", "Town1d.pl8", "Castle1d.pl8"],
    ],
    sprites: ["Sprite1a.pl8", "Sprite1b.pl8"],
    flags: "Flags1a.pl8",
    flag_at: (0x1A, -0x1C),
    mercenary_at: (0x10, -0x12),
    besieger_at: (8, -0x38),
};

/// so `base + (season - 1) * 8` lands on the same five filenames whichever
/// season it is. Read out of the table at `0x004DA050` in the shipped binary,
/// not inferred. **[V]** — `docs/decisions.md` C63.
pub const FAR: Zoom = Zoom {
    id: 2,
    set: 1,
    tile_w: 10,
    tile_h: 6,
    pitch: 12,
    half_pitch: 6,
    row_step: 3,
    cols: 40,
    rows: 128,
    view_x: 0,
    view_y: 21,
    scroll_step: 4,
    ratio: Ratio::ONE,
    around: Around::ORIGINAL,
    spill: 0,
    banks: [
        ["Base2a.pl8", "Mtns2a.pl8", "Roads2a.pl8", "Town2a.pl8", "Castle2a.pl8"],
        ["Base2a.pl8", "Mtns2a.pl8", "Roads2a.pl8", "Town2a.pl8", "Castle2a.pl8"],
        ["Base2a.pl8", "Mtns2a.pl8", "Roads2a.pl8", "Town2a.pl8", "Castle2a.pl8"],
        ["Base2a.pl8", "Mtns2a.pl8", "Roads2a.pl8", "Town2a.pl8", "Castle2a.pl8"],
    ],
    sprites: ["Sprite2a.pl8", "Sprite2b.pl8"],
    flags: "Flags2a.pl8",
    flag_at: (6, -0x15),
    mercenary_at: (6, -0x15),
    besieger_at: (2, -0x28),
};

pub const ZOOMS: [Zoom; 2] = [NEAR, FAR];

/// The frame's height, the last line a view may reach.
const FRAME_H: i32 = 480;

impl Zoom {
    pub const fn top(&self) -> i32 {
        self.view_y + self.row_step
    }

    pub const fn bottom(&self) -> i32 {
        let b = self.view_y + self.row_step * (self.rows + 1);
        let foot = self.ratio.to_plane_up(FRAME_H);
        if b > foot { foot } else { b }
    }

    pub const fn right(&self) -> i32 {
        self.view_x + self.pitch * self.cols
    }

    pub const fn clip(&self) -> Clip {
        Clip::new(self.view_x, self.top(), self.ratio.to_plane_up(self.around.edge), self.bottom())
    }

    pub const fn max_col(&self) -> i32 {
        let m = 64 - (self.cols - self.spill);
        if m < 0 { 0 } else { m }
    }

    /// C282: the zoom over a frame `extra` columns wider, those columns at
    /// negative x. Whole columns, so the original 480 columns draw as they did
    /// for a viewport [`Zoom::shift`] columns further right. A zoom that would
    /// pass the map's 64 columns shows all of them, centred.
    pub const fn widened(self, extra: i32) -> Zoom {
        if extra <= 0 {
            return self;
        }
        let z = self.filled();
        let n = (extra + z.pitch - 1) / z.pitch;
        if z.cols + n <= 64 {
            return Zoom { view_x: z.view_x - n * z.pitch, cols: z.cols + n, ..z };
        }
        Zoom { view_x: z.whole_map_x(-extra, z.right()), cols: 64, ..z }
    }

    /// C422 `[D]` ours, #638: this zoom's art, `ratio` of its pixels to a frame's, over a frame `extra`
    /// columns wider and down to the frame's last line. At [`Ratio::ONE`] it is [`Zoom::widened`].
    pub const fn reduced(self, extra: i32, ratio: Ratio) -> Zoom {
        if ratio.num == ratio.den {
            return self.widened(extra);
        }
        self.laid(extra, ratio, Around::ORIGINAL)
    }

    /// C469 `[D]` ours: [`Zoom::reduced`] with a smaller bar or panel round it. The original's far view keeps
    /// its own rows, moved up half of what the bar gives back.
    pub const fn around(self, extra: i32, ratio: Ratio, around: Around) -> Zoom {
        if around.is_original() {
            return self.reduced(extra, ratio);
        }
        let z = self.laid(extra, ratio, around);
        if self.id == FAR.id {
            let view_y = self.view_y - (Around::ORIGINAL.top - around.top) / 2;
            return Zoom { view_y, rows: self.rows, ..z };
        }
        z
    }

    const fn laid(self, extra: i32, ratio: Ratio, around: Around) -> Zoom {
        let (left, right) = (-ratio.to_plane_up(extra), ratio.to_plane_up(around.east));
        let view_y = ratio.to_plane(around.top) - self.row_step;
        let rows = self.rows_to(view_y, ratio.to_plane_up(FRAME_H));
        let fit = (right - left + self.pitch - 1) / self.pitch;
        let (cols, view_x) =
            if fit <= 64 { (fit, right - fit * self.pitch) } else { (64, self.whole_map_x(left, right)) };
        let spill = (ratio.to_plane_up(around.edge) - right + self.pitch - 1).div_euclid(self.pitch);
        let spill = if spill < 0 || cols == 64 { 0 } else { spill };
        let whole = ratio.num == ratio.den;
        let scroll_step = if whole { self.scroll_step } else { 2 * self.scroll_step };
        Zoom { view_x, view_y, cols: cols + spill, spill, rows, scroll_step, ratio, around, ..self }
    }

    /// C305, C422: the rows from `view_y` down to `foot`, the last one clipped.
    const fn rows_to(&self, view_y: i32, foot: i32) -> i32 {
        (foot - view_y + self.row_step - 1) / self.row_step - 1
    }

    /// C282: the map's 64 columns in the middle of `left..right`.
    const fn whole_map_x(&self, left: i32, right: i32) -> i32 {
        left + (right - left - 64 * self.pitch) / 2
    }

    /// C422: how many rows of [`Zoom::reduced`]'s view stand above the original's, which is in its middle.
    pub const fn rows_above(&self) -> i32 {
        (self.rows - self.base().rows) / 2 & !1
    }

    /// [D] C305, #165: on a wide frame the view runs to the frame's last line, a part-row
    /// clipped; the original stops at 474, `Clip_Vertical(0x18, 0x1DA)` in `Map_DrawPathMarker`
    /// (`0x004081A6`). FAR already shows all 128 rows, so it keeps its 408.
    const fn filled(self) -> Zoom {
        let rows = self.rows_to(self.view_y, FRAME_H);
        if rows > self.rows && rows <= 128 { Zoom { rows, ..self } } else { self }
    }

    /// C282: the original zoom this one widens.
    pub const fn base(&self) -> Zoom {
        if self.id == FAR.id { FAR } else { NEAR }
    }

    /// C282: half the columns [`Zoom::widened`] added, the left of the middle a centred view starts at.
    pub const fn half_added(&self) -> i32 {
        (self.cols - self.spill - self.base().cols) / 2
    }

    /// C282: how many columns [`Zoom::widened`] added on the left.
    pub const fn shift(&self, base: &Zoom) -> i32 {
        (base.view_x - self.view_x + self.pitch - 1) / self.pitch
    }

    /// `Map_ClampScroll` (`0x00429B1D`) `0x80 - g_mapViewRows`, with the original's rows: at the
    /// south limit row 127 stays whole and C305's filled part-row is the map's edge `[D]`.
    pub const fn max_row(&self) -> i32 {
        if self.ratio.num == self.ratio.den && self.around.is_original() || self.id == FAR.id {
            return 128 - self.base().rows;
        }
        // C422: the first even row that has row 127 whole.
        (128 - (self.bottom() - self.view_y - self.tile_h) / self.row_step) & !1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    pub row: i32,
    pub col: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    N,
    NE,
    E,
    SE,
    S,
    SW,
    W,
    NW,
}

impl Dir {
    const fn delta(self) -> (i32, i32) {
        match self {
            Dir::N => (-2, 0),
            Dir::NE => (-2, 1),
            Dir::E => (0, 1),
            Dir::SE => (2, 1),
            Dir::S => (2, 0),
            Dir::SW => (2, -1),
            Dir::W => (0, -1),
            Dir::NW => (-2, -1),
        }
    }
}

impl Viewport {
    pub const START: Viewport = Viewport { row: 0x4A, col: 0x14 };

    pub const fn new(row: i32, col: i32) -> Viewport {
        Viewport { row, col }
    }

    pub fn clamped(self, zoom: &Zoom) -> Viewport {
        Viewport {
            row: (self.row.clamp(0, zoom.max_row())) & !1,
            col: self.col.clamp(0, zoom.max_col()),
        }
    }

    pub fn scrolled(self, dir: Dir, zoom: &Zoom) -> Option<Viewport> {
        let (dr, dc) = dir.delta();
        let moved = Viewport {
            row: self.row + dr * zoom.scroll_step,
            col: self.col + dc * zoom.scroll_step,
        };
        let clamped = moved.clamped(zoom);
        (clamped != self).then_some(clamped)
    }

    pub fn centred_on_cell(row: i32, col: i32, zoom: &Zoom) -> Viewport {
        // `Map_CentreOnTile` (`0x0043278B`) 00430000.c:366: `col - 4`; C282 adds half the widened columns.
        Viewport { row: (row & !1) - 12 - zoom.rows_above(), col: col - 4 - zoom.half_added() }.clamped(zoom)
    }

    pub fn centred_on_tile(x: usize, y: usize, zoom: &Zoom) -> Viewport {
        let (row, col) = tile_to_cell(x, y);
        Viewport::centred_on_cell(row, col, zoom)
    }
}

pub type Fog<'a> = Option<&'a dyn Fn(usize, usize) -> bool>;

/// `fog` is the one input the five terrain painters of the original read that
/// is not the map, and it changes two things, each **`[V]`** out of the
/// decompilation:
///
///   `Map_DrawTile` (`0x004063C1`):
///
///   `if (g_optExploration == 1 && (bank & 0x20) == 0) { bank = 0; frame = 0; }`,
///   and `Map_DrawTileApex` (`0x00406673`) draws its overhang only under the
/// opposite test — so a mountain, a town or a castle in the dark is flat.
///
/// * **The whole off-map surround is frame 0 while the option is on**, seen or
///   not. `Map_RenderIso` (`0x0040526E`), `Map_RenderAlignedRow` (`0x00405AE9`)
///   and `Map_RenderOffsetRow` (`0x00405C2F`), all six surround arms:
///
///   `frame = g_optExploration == 1 ? 0 : cell - 0x0FFF0000;`. The sea round a
///   fogged map is never the sea.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    canvas: &mut Canvas,
    map: &MapSlot,
    lattice: &Lattice,
    assets: &MapAssets,
    view: Viewport,
    zoom: &Zoom,
    tags: &mut Tags,
    overrides: &Overrides,
    season: u8,
    fog: Fog,
) -> usize {
    let shown = Painted { ground: Ground::new(map, lattice, overrides, fog), view, zoom: *zoom, season };
    super::repaint::paint(canvas, tags, assets, &shown, Clip::WHOLE, assets.reach(zoom, season))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn blit_cell(
    canvas: &mut Canvas,
    assets: &MapAssets,
    zoom: &Zoom,
    season: u8,
    bank: usize,
    frame: usize,
    sx: i32,
    sy: i32,
    clip: Clip,
    tags: &mut Tags,
    county: u8,
) -> bool {
    let Some(sheet) = assets.bank(zoom, season, bank) else { return false };
    let Some(decoded) = sheet.frame(frame) else { return false };
    let overhang = (decoded.height as i32 - zoom.tile_h).max(0);
    // Map_DrawTile 0x004063C1: the TileBlit record is g_drawX/Y, the tile's origin, not the overhang's top.
    l2_net::trace_do!(l2_net::trace_draw::map_leaf(l2_net::trace_draw::Map::Tile, zoom.id, sx, decoded.width as i32, clip.x0, clip.x1); l2_net::trace_draw::record_at(sx, sy););
    canvas.blit_clipped_tagged(&decoded, sx, sy - overhang, clip, tags, county);
    true
}
