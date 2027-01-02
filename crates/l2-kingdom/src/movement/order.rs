use crate::kingdom::Kingdom;
use crate::movement::Routing;
use crate::station::FieldArmy;

impl Kingdom {
    /// `Unit_OrderMove` (`0x004A98FE`) — the player's move order.
    ///
    /// ```c
    /// /* 0x004A98FE */
    /// Move_BuildCostMap();  Move_FloodFill(0, unit.x, unit.y, 0);
    /// if (Move_ExtractPath(0, x, y)) {
    ///     Path_CopyToUnit(0, unit);  unit.dest = (x, y);  unit.moving = 2;
    ///     if (unit.kind == 1) Siege_Break(unit);
    ///     unit.mergeTarget = param_5;  unit[0x156..0x158] = 1;
    /// }
    /// ```
    ///
    /// [D] C311: `+0x156`..`+0x158` are written and nothing reads them; not carried.
    /// [D] C460: the route is priced by [`crate::map::CampaignMap::army_cost_map`], not `g_moveCost`,
    /// which is still rebuilt for every walk not ordered here.
    pub fn march(&mut self, army: FieldArmy, dest: (u8, u8), merge: usize) -> Option<usize> {
        self.campaign.rebuild_move_cost();
        let id = army.unit();
        let steps = crate::movement::repath(
            &self.campaign.map.army_cost_map(),
            &mut self.campaign.units,
            id,
            dest,
            Routing::Direct,
        )?;
        crate::siege::break_siege(&self.counties, &mut self.campaign.units, id);
        if let Some(u) = self.campaign.units.get_mut(id) {
            u.merge_target = merge as u8;
        }
        Some(steps)
    }

    /// B401: whether an order to `dest` gets there this season: [`Self::march`]'s route, charged as
    /// `Unit_StepOnce` (`0x0046634D`) charges it. `Unit_Step` (`0x00465D28`) takes the last step while any
    /// move is left. A merchant's square, or one of the owner's or an ally's, has entry code 1 or 3, never a field's 8 [V]
    /// (`00460000.c:4248-4269`, and `:4284-4287`, `:4303` where `Diplo_ActionAllowed` `0x004A16F7` refuses an ally).
    pub fn arrives(&self, unit: usize, dest: (u8, u8)) -> bool {
        let Some(u) = self.campaign.units.get(unit) else { return false };
        let cost = self.campaign.map.army_cost_map();
        let field = crate::movement::flood_fill(&cost, u.tile(), Routing::Direct);
        let path = crate::movement::extract_path(&cost, &field, dest).unwrap_or_default();
        let Some((_, walked)) = path.split_last() else { return false };
        let ally = self.realms.get(u.owner as usize).map_or(0, |r| r.ally);
        let charge = |&(x, y): &(u8, u8)| {
            let other = self.campaign.units.at(x, y).and_then(|o| self.campaign.units.get(o));
            let over = other.is_some_and(|o| o.kind == crate::UnitKind::Merchant || o.owner == u.owner || (o.owner != 0 && o.owner == ally));
            i32::from(cost.at(x, y)).min(if over { crate::tables::STEP_COST_OPEN } else { i32::MAX })
        };
        walked.iter().map(charge).sum::<i32>() < u.moves_left()
    }
}
