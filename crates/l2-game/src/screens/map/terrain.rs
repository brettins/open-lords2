use super::*;
use l2_view::pulses::Pulse;

impl MapScreen {
    pub(super) fn tiles_with(ctx: &Ctx, county: u8, bit: u8) -> Vec<usize> {
        let map = &ctx.game.kingdom.campaign.map;
        (0..map.terrain.len())
            .filter(|&t| map.county[t] == county && map.flags[t] & bit != 0)
            .collect()
    }

    pub(super) fn settlements(ctx: &Ctx, county: u8) -> Vec<usize> {
        Self::tiles_with(ctx, county, l2_kingdom::map::flags::SETTLEMENT)
    }

    pub fn settlements_for_test(ctx: &Ctx, county: u8) -> Vec<usize> {
        Self::settlements(ctx, county)
    }

    pub fn industry_sites_for_test(&self) -> Vec<(usize, u8, usize, u8)> {
        self.industry_sites.iter().map(|s| (s.tile, s.county, s.commodity, s.frame)).collect()
    }

    /// The constant is still spelled `CASTLE` in `l2-kingdom` and its own doc
    /// comment explains why (`docs/decisions.md` C25); the bit is the town.
    pub fn town(ctx: &Ctx, county: u8) -> Vec<usize> {
        Self::tiles_with(ctx, county, l2_kingdom::map::flags::CASTLE)
    }

    /// * the `dx + W * dy` rule, `[V]` 10,971/10,971 in `l2-formats`;
    /// * every town block of all 44 shipped maps, swept: `part` runs 0, 1, 2, 3
    ///   over `(x, y)`, `(x+1, y)`, `(x, y+1)`, `(x+1, y+1)`;
    /// * **`County_FindTownTile` (`0x00467FD1`), which never reads `part` at
    ///   all.** It sweeps the grid in index order — `for y { for x { … } }`, the
    ///   same order [`MapScreen::tiles_with`] produces — counting the county's
    /// `flags & 0x40` tiles.
    ///
    ///   2nd**. Bank `0x80` is the *only* gate on `Sprite_TopIt` being called at
    ///   all (`FUN_00405EB5`: `if (tile.bank & 0x80) Sprite_TopIt(…)`), so the
    ///   original does not even *visit* the tile we were drawing on.
    pub(super) fn town_quadrant(ctx: &Ctx, county: u8, part: usize) -> Option<usize> {
        let town = Self::town(ctx, county);
        if town.len() != 4 || part > 3 {
            return None;
        }
        let origin = *town.first()?;
        let tile = origin + part % 2 + (part / 2) * l2_kingdom::map::MAP_DIM;
        town.contains(&tile).then_some(tile)
    }

    pub fn zoom(&self) -> &Zoom {
        &self.zoom
    }

    pub fn viewport(&self) -> Viewport {
        self.view
    }

    pub fn map_clip(&self) -> Clip {
        self.zoom.clip()
    }

    pub(super) fn ensure(&mut self, ctx: &Ctx) {
        if !self.opened {
            self.open_on_the_player(ctx);
        }
        self.settle_industry(ctx);
        let key = (
            ctx.game.map_slot,
            self.zoom.id,
            self.view,
            ctx.game.kingdom.turn_count,
            ctx.game.kingdom.season,
            Self::field_digest(ctx),
            Self::castle_key(ctx),
            self.industry_key(),
            Self::fog_key(ctx),
        );
        if self.built == Some(key) {
            return;
        }
        if self.holding_art_for_the_dark() {
            return;
        }
        let Some(slot) = ctx.assets.slot(ctx.game.map_slot) else {
            return;
        };
        let mut lattice = Lattice::build(&slot);
        let mut overrides = Self::tile_graphics(ctx);
        Self::add_coast(ctx, &mut lattice, &slot, &mut overrides);
        self.add_industry_graphics(&mut overrides);
        self.base.clear(ctx.assets.ink.background);
        self.tags.clear();
        let hidden = |x: usize, y: usize| {
            ctx.game.hides_tile(l2_kingdom::map::index(x as u8, y as u8))
        };
        let fog: campaign::Fog =
            if ctx.game.kingdom.options.exploration { Some(&hidden) } else { None };
        l2_net::trace_do!(l2_net::trace_draw::capture(););
        campaign::draw(
            &mut self.base,
            &slot,
            &lattice,
            &ctx.assets.map,
            self.view,
            &self.zoom,
            &mut self.tags,
            &overrides,
            ctx.game.kingdom.season,
            fog,
        );
        l2_net::trace_do!(l2_net::trace_draw::captured("map-base"););
        self.built = Some(key);
    }

    pub(super) fn fog_key(ctx: &Ctx) -> u64 {
        if !ctx.game.kingdom.options.exploration {
            return 0;
        }
        let mut n: u64 = 1;
        for tile in 0..l2_kingdom::MAP_TILES {
            n = n.wrapping_mul(0x100_0000_01B3).wrapping_add(ctx.game.hides_tile(tile) as u64 + 1);
        }
        n
    }

    pub fn tile_graphics(ctx: &Ctx) -> campaign::Overrides {
        let mut out = Self::town_graphics(ctx);
        Self::add_field_graphics(ctx, &mut out);
        Self::add_dwelling_graphics(ctx, &mut out);
        Self::add_saved_frames(ctx, &mut out);
        out
    }

    /// County_UpdateDwellings 0x004684C6 and Unit_BurnDwelling 0x00468AE2 write `frame` with `content`.
    fn add_dwelling_graphics(ctx: &Ctx, out: &mut campaign::Overrides) {
        use l2_kingdom::map::{dwelling_frame, flags, terrain};
        let slot = ctx.assets.slot(ctx.game.map_slot);
        let k = &ctx.game.kingdom;
        let map = &k.campaign.map;
        for id in k.county_ids() {
            for &plot in &k.counties[id].dwelling_plots {
                let t = plot as usize;
                let (x, y) = l2_kingdom::map::coords(t);
                let (x, y) = (x as usize, y as usize);
                let content = map.terrain[t];
                if map.flags[t] & flags::PLOT != 0 {
                    if (terrain::DWELLING..=terrain::DWELLING_BURNT).contains(&content) {
                        out.set(x, y, map.bank[t], dwelling_frame(content));
                    }
                } else if content == 0 {
                    let file = || slot.as_ref().map(|s| s.at(Plane::GfxIndex, x, y));
                    if let Some(ground) = map.saved_frame.get(t).copied().or_else(file) {
                        out.set(x, y, map.bank[t], ground);
                    }
                }
            }
        }
    }

    /// `FUN_0046DBF5` / `FUN_0046DD34` over the lattice; sea is `g_tiles[t].flags & 4`.
    /// [D] seed: the original's is the live `DAT_00591564`, not in a save; ours the slot.
    pub(super) fn add_coast(
        ctx: &Ctx,
        lattice: &mut Lattice,
        slot: &l2_formats::maps::MapSlot,
        out: &mut campaign::Overrides,
    ) {
        let map = &ctx.game.kingdom.campaign.map;
        let sea = |x: usize, y: usize| {
            let t = l2_kingdom::map::index(x as u8, y as u8);
            map.flags.get(t).is_some_and(|f| f & l2_kingdom::map::flags::NO_COUNTY != 0)
        };
        for (x, y, frame) in lattice.dress(&sea, 0x2A5 + ctx.game.map_slot as u32) {
            let bank = out.get(x, y).map_or(slot.at(Plane::GfxBank, x, y), |(b, _)| b);
            out.set(x, y, bank, frame);
        }
    }

    /// Map_DrawTile 0x004063C1: bank `g_tiles[t].bank & 0x1c`, frame `g_tiles[t].frame`;
    /// a loaded save's block 0 holds both [V]. Towns and fields keep ours' overlay [I].
    fn add_saved_frames(ctx: &Ctx, out: &mut campaign::Overrides) {
        let map = &ctx.game.kingdom.campaign.map;
        if map.frame.len() != map.bank.len() {
            return;
        }
        for tile in 0..map.frame.len() {
            let (x, y) = l2_kingdom::map::coords(tile);
            if out.get(x as usize, y as usize).is_none() {
                out.set(x as usize, y as usize, map.bank[tile], map.frame[tile]);
            }
        }
    }

    /// `Terrain_Set` (`0x0046D7F4`) is the game's single writer of a tile's
    /// `content` byte and it picks the graphic at the same moment; the frame it
    /// writes is a pure function of the new terrain
    /// whatever frame the tile already had, so it can be recomputed from the
/// file. [`l2_view::campaign::field_graphic`] is that
    /// function and carries the derivation.
    pub(super) fn add_field_graphics(ctx: &Ctx, out: &mut campaign::Overrides) {
        let Some(slot) = ctx.assets.slot(ctx.game.map_slot) else { return };
        let map = &ctx.game.kingdom.campaign.map;
        for tile in 0..map.terrain.len() {
            if map.flags[tile] & l2_kingdom::map::flags::FARMLAND == 0 {
                continue;
            }
            let (x, y) = l2_kingdom::map::coords(tile);
            let stored = slot.at(Plane::GfxIndex, x as usize, y as usize);
            let (bank, frame) = campaign::field_graphic(map.terrain[tile], stored);
            out.set(x as usize, y as usize, bank, frame);
        }
    }

    pub(super) fn field_digest(ctx: &Ctx) -> u64 {
        let map = &ctx.game.kingdom.campaign.map;
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for tile in 0..map.terrain.len() {
            if map.flags[tile] & l2_kingdom::map::flags::FARMLAND == 0 {
                continue;
            }
            h ^= u64::from(map.terrain[tile]) ^ (tile as u64);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        for &f in &map.frame {
            h = (h ^ u64::from(f)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        let k = &ctx.game.kingdom;
        for &t in k.county_ids().flat_map(|id| &k.counties[id].dwelling_plots) {
            let t = t as usize;
            h = (h ^ u64::from(map.terrain[t]) ^ u64::from(map.flags[t]) << 8).wrapping_mul(0x0000_0100_0000_01b3);
        }
        h
    }

    /// **Put the towns back.** `Counties_PlaceSites` (`0x00468D4F`) rewrites
    /// every county's 2 × 2 town block at load.
    ///
    /// `FUN_0046ac22` stamps `frame = base + quadTable[part]`.
    pub fn town_graphics(ctx: &Ctx) -> campaign::Overrides {
        let mut out = campaign::Overrides::new();
        let Some(slot) = ctx.assets.slot(ctx.game.map_slot) else { return out };
        let k = &ctx.game.kingdom;
        for id in k.county_ids() {
            let pop = k.counties[id].population;
            let base = TOWN_FRAME_BASE
                .iter()
                .find(|(limit, _)| pop < *limit)
                .map_or(55, |(_, base)| *base);
            for tile in Self::town(ctx, id as u8) {
                let (x, y) = l2_kingdom::map::coords(tile);
                let stored = slot.at(Plane::GfxIndex, x as usize, y as usize);
                out.set(x as usize, y as usize, TOWN_BANK, base + stored);
            }
            Self::castle_graphics(ctx, id as u8, &mut out);
        }
        out
    }

    pub(super) fn add_industry_graphics(&self, out: &mut campaign::Overrides) {
        for site in &self.industry_sites {
            let (x, y) = l2_kingdom::map::coords(site.tile);
            out.set(x as usize, y as usize, TOWN_BANK, site.frame);
        }
    }

    /// The original does not look: `County_PlaceResourceSites` stores each
    /// site's tile on the record at load (`Industry.siteTile`, county `+0x298 +
    /// c*0x18`) and every reader indexes it. We derive it from the settlement
    /// bit
    /// [`l2_kingdom::map::industry_site`] carries the argument for deriving
/// and cache the answer here:
    pub(super) fn rebuild_industry_sites(&mut self, ctx: &Ctx) {
        // [D] A load restarts each site at its rest frame; `Save_Read` (`0x004ADFE6`) restores `g_tiles`'
        // frame byte, but our own saves do not hold the screen's frame.
        let slot = Some((ctx.game.map_slot, ctx.game.worlds));
        if self.industry_slot == slot {
            return;
        }
        self.industry_slot = slot;
        self.industry_sites.clear();
        let k = &ctx.game.kingdom;
        for id in k.county_ids() {
            for c in l2_kingdom::tables::Commodity::ALL {
                let Some(tile) = l2_kingdom::map::industry_site(&k.campaign.map, id as u8, c)
                else {
                    continue;
                };
                self.industry_sites.push(IndustrySite {
                    tile,
                    county: id as u8,
                    commodity: c.index(),
                    frame: Self::industry_rest_frame(ctx, tile, c.index()),
                });
            }
        }
    }

    pub(super) fn industry_rest_frame(ctx: &Ctx, tile: usize, commodity: usize) -> u8 {
        let c = commodity.min(3);
        let terrain = ctx.game.kingdom.campaign.map.terrain.get(tile).copied().unwrap_or(0);
        match l2_kingdom::map::industry_state(terrain) {
            Some((_, l2_kingdom::map::SiteState::Wrecked)) => l2_kingdom::map::terrain::INDUSTRY_WRECKED_FRAME[c],
            _ => l2_kingdom::map::terrain::INDUSTRY_IDLE_FRAME[c],
        }
    }

    /// `Industry_ProduceAll` (`0x0044E852`) ends each site's season in `Industry_UpdateSiteTile`
    /// (`0x0044EDC2`), which writes the idle frame at an output below 1, on hidden tiles too (00440000.c:9657-9670 [V]).
    /// Also called from `ensure`: `animate` is off on the fade's `g_screenId` `0x23`/`0x24` [V].
    /// [D] `FUN_00439CC2` (`0x00439CC2`, 00430000.c:5386) also writes it when men drop on a running
    /// site with output below 1; ours does not, as this frame is the screen's and the drop is the kingdom's.
    fn settle_industry(&mut self, ctx: &Ctx) {
        self.rebuild_industry_sites(ctx);
        let k = &ctx.game.kingdom;
        if self.industry_turn == Some(k.turn_count) {
            return;
        }
        self.industry_turn = Some(k.turn_count);
        for site in &mut self.industry_sites {
            if k.counties[site.county as usize].industry[site.commodity].made_nothing() {
                site.frame = Self::industry_rest_frame(ctx, site.tile, site.commodity);
            }
        }
    }

    pub(super) fn step_industry(&mut self, ctx: &Ctx) -> bool {
        self.settle_industry(ctx);
        let k = &ctx.game.kingdom;
        let pulses = &ctx.game.pulses;
        let mut moved = false;
        // `FUN_00451F1A` (`0x00451F1A`) stepped `DAT_0053E9A4` on `g_pulse80`. C284.
        if pulses.fired(Pulse::P80) {
            moved |= !super::paint::damage_tiles(self, ctx).is_empty();
        }
        for site in &mut self.industry_sites {
            let terrain = k.campaign.map.terrain.get(site.tile).copied().unwrap_or(0);
            let working = matches!(
                l2_kingdom::map::industry_state(terrain),
                Some((_, l2_kingdom::map::SiteState::Working))
            );
            if !working {
                let rest = Self::industry_rest_frame(ctx, site.tile, site.commodity);
                if site.frame != rest {
                    site.frame = rest;
                    moved = true;
                }
                continue;
            }
            if ctx.game.hides_tile(site.tile) {
                continue;
            }
            let output = k
                .counties
                .get(site.county as usize)
                .map_or(0, |c| c.industry[site.commodity].output);
            if !pulses.fired(campaign::industry_pulse(output)) {
                continue;
            }
            site.frame = campaign::industry_step(site.commodity, site.frame);
            moved = true;
        }
        moved
    }

    pub(super) fn industry_key(&self) -> u64 {
        let mut n: u64 = 0;
        for site in &self.industry_sites {
            n = n.wrapping_mul(0x100_0001).wrapping_add(site.frame as u64);
        }
        n
    }

    pub(super) fn castle_key(ctx: &Ctx) -> u64 {
        let k = &ctx.game.kingdom;
        let mut n: u64 = 0;
        for id in k.county_ids() {
            let c = &k.counties[id];
            n = n
                .wrapping_mul(0x100_0001)
                .wrapping_add(c.castle_type as u64)
                .wrapping_mul(0x101)
                .wrapping_add(c.castle_degraded as u64)
                .wrapping_mul(0x101)
                .wrapping_add(c.castle_percent as u64);
        }
        n
    }

    /// **Put the castle there at all.** `Castle_StampTile` (`0x0046826C`), the
    /// half of it that is artwork.
    ///
    /// Bank `0x10` is `(0x10 & 0x1C) >> 2 == 4`, `Castle1a.pl8` / `Castle2a.pl8`
    /// —
    /// `Gfx_LoadCountyMode` with the frame indices unchanged, so these numbers
    /// are season-independent. The install ships `Castle1a … Castle1d` and
    /// `Castle2a … Castle2d`, the same four-suffix shape as `Base`, `Mtns`,
    /// `Roads` and `Town`. `[V]`
    pub(super) fn castle_graphics(ctx: &Ctx, county: u8, out: &mut campaign::Overrides) {
        let c = &ctx.game.kingdom.counties[county as usize];
        let Some(stamp) =
            l2_kingdom::map::castle_stamp(c.castle_type, c.castle_degraded, c.castle_percent)
        else {
            return;
        };
        for (quadrant, tile) in
            l2_kingdom::map::castle_plot_tiles(&ctx.game.kingdom.campaign.map, county)
                .into_iter()
                .enumerate()
        {
            let (x, y) = l2_kingdom::map::coords(tile);
            out.set(x as usize, y as usize, stamp.bank, stamp.frames[quadrant]);
        }
    }

    pub(super) fn ensure_minimap(&mut self, ctx: &Ctx) {
        if self.minimap_slot == Some(ctx.game.map_slot) {
            return;
        }
        self.minimap = ctx.assets.minimap(ctx.game.map_slot);
        self.minimap_slot = Some(ctx.game.map_slot);
    }
}
