//! [D] ours, #232: the map's ground, kept from one picture to the next.

use super::*;

/// The dressed coast and what it was made from.
pub(super) struct Coast {
    bare: Lattice,
    sea: Vec<bool>,
    seed: u32,
    lattice: Lattice,
    tiles: Vec<(usize, usize, u8)>,
}

impl MapScreen {
    /// `base` and `tags` brought to this view. The game's ground is read whole each time; only the
    /// painting is spared.
    pub(super) fn paint_ground(&mut self, ctx: &Ctx, slot: &l2_formats::maps::MapSlot) {
        let mut overrides = Self::tile_graphics(ctx);
        self.add_coast(ctx, slot, &mut overrides);
        self.add_industry_graphics(&mut overrides);
        let Some(coast) = &self.coast else { return };
        let hidden = |x: usize, y: usize| ctx.game.hides_tile(l2_kingdom::map::index(x as u8, y as u8));
        let fog: campaign::Fog = if ctx.game.kingdom.options.exploration { Some(&hidden) } else { None };
        let now = campaign::Painted {
            ground: campaign::Ground::new(slot, &coast.lattice, &overrides, fog),
            view: self.view,
            zoom: self.zoom,
            season: ctx.game.kingdom.season,
        };
        // A trace records every tile the original draws.
        l2_net::trace_do!(if l2_net::trace::on() { self.painted = None; } l2_net::trace_draw::capture(););
        self.painted_cells = campaign::repaint(&mut self.base, &mut self.tags, &ctx.assets.map, &mut self.painted, now, ctx.assets.ink.background);
        l2_net::trace_do!(l2_net::trace_draw::captured("map-base"););
    }

    /// `FUN_0046DBF5` / `FUN_0046DD34` over the lattice; sea is `g_tiles[t].flags & 4`.
    /// [D] seed: the original's is the live `DAT_00591564`, not in a save; ours the slot.
    /// [D] #232: the original dresses on a new map, a load and a return from battle (`dress.rs`) `[V]`; ours when an input changes.
    fn add_coast(&mut self, ctx: &Ctx, slot: &l2_formats::maps::MapSlot, out: &mut campaign::Overrides) {
        let flags = &ctx.game.kingdom.campaign.map.flags;
        let sea: Vec<bool> = flags.iter().map(|f| f & l2_kingdom::map::flags::NO_COUNTY != 0).collect();
        let (bare, seed) = (Lattice::build(slot), 0x2A5 + ctx.game.map_slot as u32);
        if !self.coast.as_ref().is_some_and(|c| c.seed == seed && c.sea == sea && c.bare == bare) {
            let mut lattice = bare.clone();
            let is_sea = |x: usize, y: usize| sea.get(l2_kingdom::map::index(x as u8, y as u8)) == Some(&true);
            let tiles = lattice.dress(&is_sea, seed);
            self.coast = Some(Coast { bare, sea, seed, lattice, tiles });
        }
        for &(x, y, frame) in self.coast.iter().flat_map(|c| &c.tiles) {
            let bank = out.get(x, y).map_or(slot.at(Plane::GfxBank, x, y), |(b, _)| b);
            out.set(x, y, bank, frame);
        }
    }
}
