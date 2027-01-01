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
}
