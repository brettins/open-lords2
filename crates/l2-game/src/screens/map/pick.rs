//! `Map_ResolvePick` (`0x0046D5FE`): what a click on the campaign map names, read once for the
//! left button (`Map_Click` `0x0043CE1A`), the right (`FUN_0043CAF4` `0x0043CAF4`) and the tile
//! panel. CNEW-garrison-lifecycle.

use super::*;
use l2_kingdom::map::{self, flags, terrain};

/// `Map_ResolvePick` (`0x0046D5FE`)'s outputs, read at the block corner: `g_pickedTileCounty`
/// (`+7`), `_g_pickedTileFlags` (`+1`), `DAT_0057CB2C` (`+0`) and `g_pickedTileUnit` (`+5`).
/// `Map_Click` (`0x0043CE1A`) reads the owner off the county, not `DAT_005681D0` [V].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pick {
    pub tile: usize,
    pub county: u8,
    pub flags: u8,
    pub graphic: u8,
    pub unit: usize,
}

impl Pick {
    /// ```c
    /// /* 0x0046D5FE */
    /// county = g_tiles[t].county;  owner = g_counties[county].owner;
    /// w = (flags & 0x80) ? (graphic < 0x15 ? 1 : 2) : (flags & 0x40) ? 2 : 1;
    /// if (county == 0x20) county = 0;
    /// corner = w < 2 ? t : t - (part & 0xF) % w * 8 - (part & 0xF) / w * 0x200;
    /// flags, unit, graphic = g_tiles[corner];
    /// if ((g_tiles[corner].flags & 0x80) && graphic == 0x14) flags = 0;
    /// if ((flags & 0x10) && graphic == 0) flags = 0;
    /// ```
    ///
    /// [I] CNEW-garrison-lifecycle: the corner is `County_FindCastleTile` (`0x00468121`)'s or `County_FindTownTile`
    /// (`0x00467FD1`)'s first tile in index order; `CampaignMap` does not carry the part nibble `+4`.
    pub fn resolve(game: &crate::game::Game, clicked: usize) -> Pick {
        let m = &game.kingdom.campaign.map;
        let raw = m.county[clicked];
        let county = if raw == 0x20 { 0 } else { raw };
        let (f, g) = (m.flags[clicked], m.terrain[clicked]);
        let tile = if f & flags::SETTLEMENT != 0 && g >= terrain::CASTLE_FROM {
            map::castle_tile(m, raw).unwrap_or(clicked)
        } else if f & flags::SETTLEMENT == 0 && f & flags::CASTLE != 0 {
            (0..map::MAP_TILES)
                .find(|&t| m.county[t] == raw && m.flags[t] & flags::CASTLE != 0)
                .unwrap_or(clicked)
        } else {
            clicked
        };
        let graphic = m.terrain[tile];
        let mut picked = m.flags[tile];
        if picked & flags::SETTLEMENT != 0 && graphic == terrain::CASTLE_PLOT {
            picked = 0;
        }
        if picked & flags::PLOT != 0 && graphic == 0 {
            picked = 0;
        }
        let (x, y) = map::coords(tile);
        let unit = game.kingdom.campaign.units.at(x, y).unwrap_or(0);
        Pick { tile, county, flags: picked, graphic, unit }
    }
}

impl MapScreen {
    /// `Map_PickTile` (`0x00429BA4`) and [`Pick::resolve`], then two departures for both buttons:
    /// [D] C58, a figure drawn past its tile is picked by its pixels, and no garrison is
    /// (`Unit_LinkToTile` `0x0046EDDF`, CNEW-garrison-lifecycle); [D] C57, so is a settlement's art.
    pub fn pick_at(&self, ctx: &Ctx, x: i32, y: i32) -> Option<Pick> {
        let (tx, ty) = self.pick_tile(x, y)?;
        let mut p = Pick::resolve(ctx.game, map::index(tx, ty));
        if p.unit == 0 {
            let units = &ctx.game.kingdom.campaign.units;
            let figure = units.iter().find(|&(id, u)| u.is_linked() && self.unit_sprite_covers(ctx, id, u, x, y));
            p.unit = figure.map_or(0, |(id, _)| id);
        }
        if p.unit == 0 && p.flags & (flags::SETTLEMENT | flags::CASTLE) == 0 {
            if let Some(t) = self.settlement_art_at(ctx, p.county, x, y) {
                p = Pick::resolve(ctx.game, t);
            }
        }
        Some(p)
    }

    /// [D] C57: `Map_PickTile` (`0x00429BA4`) never looks at a pixel, so the top of a mine belongs
    /// to the tile behind it; ours lets the county's `0x80` art answer.
    fn settlement_art_at(&self, ctx: &Ctx, county: u8, x: i32, y: i32) -> Option<usize> {
        if county == 0 || !self.map_clip().contains(x, y) {
            return None;
        }
        let slot = ctx.assets.slot(ctx.game.map_slot)?;
        Self::settlements(ctx, county).into_iter().find(|&tile| {
            let (tx, ty) = map::coords(tile);
            let (row, col) = campaign::tile_to_cell(tx as usize, ty as usize);
            let (sx, sy) = campaign::cell_to_screen(self.view, &self.zoom, row, col);
            let bank_byte = slot.at(Plane::GfxBank, tx as usize, ty as usize);
            let frame = slot.at(Plane::GfxIndex, tx as usize, ty as usize) as usize;
            let bank = ((bank_byte & campaign::BANK_MASK) >> 2) as usize;
            let season = ctx.game.kingdom.season;
            let Some(sheet) = ctx.assets.map.bank(&self.zoom, season, bank) else { return false };
            let Some(decoded) = sheet.frame(frame) else { return false };
            let overhang = (decoded.height as i32 - self.zoom.tile_h).max(0);
            let (dx, dy) = (x - sx, y - (sy - overhang));
            dx >= 0
                && dy >= 0
                && dx < decoded.width as i32
                && dy < decoded.height as i32
                && decoded.opaque[dy as usize * decoded.width as usize + dx as usize]
        })
    }
}
