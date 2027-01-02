//! [D] ours, #232: the map's ground kept between frames. The original paints every tile again each frame
//! (`Map_RenderIso` `0x0040526E`) `[V]`; a scroll here moves what stays in view and paints the rest.

use super::*;
use crate::canvas::{Canvas, Clip, Tags};
use l2_formats::maps::Plane;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Cell {
    bank: u8,
    frame: u8,
    county: u8,
    /// `Map_DrawTileApex` (`0x00406673`) draws nothing on a tile in the dark. `[V]`
    flat: bool,
    tile: bool,
}

/// Every cell of a map: all that [`draw`] reads of the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ground {
    cells: Vec<Cell>,
}

impl Ground {
    pub fn new(map: &MapSlot, lattice: &Lattice, overrides: &Overrides, fog: Fog) -> Ground {
        let cell = |row: i32, col: i32| match lattice.tile(row, col) {
            Some((x, y)) if fog.is_some_and(|hidden| hidden(x, y)) => {
                Cell { county: map.county_at(x, y), flat: true, tile: true, ..Cell::default() }
            }
            Some((x, y)) => {
                let (bank, frame) = overrides
                    .get(x, y)
                    .unwrap_or((map.at(Plane::GfxBank, x, y), map.at(Plane::GfxIndex, x, y)));
                // `Map_ResolvePick` (`0x0046D5FE`) reads `tile.bank & 0x1c`; at run time the byte also
                // carries 0x01, 0x20, 0x40 and 0x80 (`County_FindTownTile`, `FUN_0046AC22`).
                Cell { bank: (bank & BANK_MASK) >> 2, frame, county: map.county_at(x, y), flat: false, tile: true }
            }
            // The six surround arms: `frame = g_optExploration == 1 ? 0 : cell - 0x0FFF0000`.
            None => Cell { frame: if fog.is_some() { 0 } else { lattice.surround(row, col) }, ..Cell::default() },
        };
        let rows = 0..LATTICE_H as i32;
        Ground { cells: rows.flat_map(|row| (0..LATTICE_W as i32).map(move |col| (row, col))).map(|(r, c)| cell(r, c)).collect() }
    }

    fn at(&self, row: i32, col: i32) -> Cell {
        // [D] C469: past the map's east corner, its surround again: rows 0 to 31 hold no tile from column 49 on.
        let east = col >= LATTICE_W as i32 && (0..LATTICE_H as i32).contains(&row);
        let (row, col) = if east { (row & 31, 49 + col % 16) } else { (row, col) };
        if row < 0 || col < 0 || row >= LATTICE_H as i32 || col >= LATTICE_W as i32 {
            return Cell::default();
        }
        self.cells[row as usize * LATTICE_W + col as usize]
    }
}

/// A painted view of a [`Ground`], and all its picture depends on beside the sheets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Painted {
    pub ground: Ground,
    pub view: Viewport,
    pub zoom: Zoom,
    pub season: u8,
}

/// Changed cells past which the whole view is painted again.
const MAX_PATCHES: usize = 16;

/// Brings `canvas` and `tags` from `last`'s picture to `now`'s, the one [`draw`] paints on a clear
/// canvas. Returns the cells painted.
pub fn repaint(
    canvas: &mut Canvas,
    tags: &mut Tags,
    assets: &MapAssets,
    last: &mut Option<Painted>,
    now: Painted,
    background: u8,
) -> usize {
    let reach = assets.reach(&now.zoom, now.season);
    let clip = now.zoom.clip();
    let clip = Clip { x0: clip.x0.max(canvas.left()), x1: clip.x1.min(canvas.right()), ..clip };
    let stale = last.as_ref().and_then(|l| {
        if (l.zoom, l.season) != (now.zoom, now.season) || (l.view.row - now.view.row) & 1 != 0 {
            return None;
        }
        let by = ((l.view.col - now.view.col) * now.zoom.pitch, (l.view.row - now.view.row) * now.zoom.row_step);
        if by.0.abs() >= clip.width() || by.1.abs() >= clip.height() {
            return None;
        }
        let mut stale = edges(&now.zoom, clip, by, reach);
        stale.extend(changed(l, &now, reach)?);
        Some((by, stale))
    });
    let mut painted = 0;
    match stale {
        Some((by, stale)) => {
            shift(&mut canvas.pixels, canvas.width, canvas.origin, clip, by);
            shift(&mut tags.ids, tags.width, tags.origin, clip, by);
            for part in stale.iter().map(|c| meet(*c, clip)).filter(|c| c.width() > 0 && c.height() > 0) {
                canvas.fill_rect(part.x0, part.y0, part.width(), part.height(), background);
                untag(tags, part);
                painted += paint(canvas, tags, assets, &now, part, reach);
            }
        }
        None => {
            canvas.clear(background);
            tags.clear();
            painted = paint(canvas, tags, assets, &now, Clip::WHOLE, reach);
        }
    }
    *last = Some(now);
    painted
}

/// `[D]` The parts of the view a scroll `by` pixels leaves wrong: the strips it uncovers, and the pixels a
/// row below the view reaches up into, which has either left the view or just joined it.
fn edges(zoom: &Zoom, clip: Clip, by: (i32, i32), reach: (i32, i32)) -> Vec<Clip> {
    let (dx, dy) = by;
    let mut out = Vec::new();
    if dy != 0 {
        let below = zoom.view_y + (zoom.rows + 1) * zoom.row_step + dy.min(0);
        out.push(Clip { y0: below - reach.1, ..clip });
        out.push(Clip { y1: clip.y0 + dy, ..clip });
    }
    if dx != 0 {
        out.push(Clip { x0: clip.x1 + dx, ..clip });
        out.push(Clip { x1: clip.x0.max(zoom.view_x) + dx.max(0) + reach.0, ..clip });
    }
    out
}

/// The boxes of the cells whose picture differs, or `None` for more than [`MAX_PATCHES`].
fn changed(last: &Painted, now: &Painted, reach: (i32, i32)) -> Option<Vec<Clip>> {
    let mut out = Vec::new();
    if last.ground == now.ground {
        return Some(out);
    }
    for (row, col) in cells(now) {
        if last.ground.at(row, col) != now.ground.at(row, col) {
            if out.len() == MAX_PATCHES {
                return None;
            }
            out.push(cell_box(now, row, col, reach));
        }
    }
    Some(out)
}

/// The view's cells in the original's painting order.
fn cells(p: &Painted) -> impl Iterator<Item = (i32, i32)> {
    let (view, cols) = (p.view, p.zoom.cols);
    (view.row..=view.row + p.zoom.rows)
        .flat_map(move |row| (0..cols + (row & 1)).map(move |dc| (row, view.col + dc)))
}

fn cell_box(p: &Painted, row: i32, col: i32, reach: (i32, i32)) -> Clip {
    let (x, y) = cell_to_screen(p.view, &p.zoom, row, col);
    Clip::new(x, y - reach.1, x + p.zoom.tile_w + reach.0, y + p.zoom.tile_h)
}

/// The cells that reach into `part`, clipped to it.
pub(super) fn paint(
    canvas: &mut Canvas,
    tags: &mut Tags,
    assets: &MapAssets,
    p: &Painted,
    part: Clip,
    reach: (i32, i32),
) -> usize {
    let clip = meet(p.zoom.clip(), part);
    let mut painted = 0;
    for (row, col) in cells(p) {
        let covers = meet(cell_box(p, row, col, reach), clip);
        if covers.width() <= 0 || covers.height() <= 0 {
            continue;
        }
        let (sx, sy) = cell_to_screen(p.view, &p.zoom, row, col);
        let cell = p.ground.at(row, col);
        let clip = if cell.flat { Clip { y0: clip.y0.max(sy), ..clip } } else { clip };
        let done = blit_cell(
            canvas, assets, &p.zoom, p.season, cell.bank as usize, cell.frame as usize, sx, sy, clip, tags, cell.county,
        );
        painted += usize::from(done && cell.tile);
    }
    painted
}

fn meet(a: Clip, b: Clip) -> Clip {
    Clip::new(a.x0.max(b.x0), a.y0.max(b.y0), a.x1.min(b.x1), a.y1.min(b.y1))
}

/// `clip`'s pixels moved `by` inside it; what comes from outside it keeps its old value.
fn shift(plane: &mut [u8], width: usize, origin: i32, clip: Clip, by: (i32, i32)) {
    if by == (0, 0) {
        return;
    }
    let to = meet(clip, Clip::new(clip.x0 + by.0, clip.y0 + by.1, clip.x1 + by.0, clip.y1 + by.1));
    let at = |x: i32, y: i32| y as usize * width + (x + origin) as usize;
    let mut row = |y: i32| {
        let from = at(to.x0 - by.0, y - by.1);
        plane.copy_within(from..from + to.width() as usize, at(to.x0, y));
    };
    if by.1 > 0 {
        (to.y0..to.y1).rev().for_each(&mut row);
    } else {
        (to.y0..to.y1).for_each(&mut row);
    }
}

fn untag(tags: &mut Tags, part: Clip) {
    for y in part.y0..part.y1 {
        let from = y as usize * tags.width + (part.x0 + tags.origin) as usize;
        tags.ids[from..from + part.width() as usize].fill(0);
    }
}
