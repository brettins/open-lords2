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
    /// [D] CNEW-garrison-lifecycle: `+0x156`..`+0x158` are written and nothing reads them; not carried.
    pub fn march(&mut self, army: FieldArmy, dest: (u8, u8), merge: usize) -> Option<usize> {
        self.campaign.rebuild_move_cost();
        let id = army.unit();
        let steps = crate::movement::repath(
            &self.campaign.move_cost,
            &self.campaign.map,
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
