use super::*;

impl Fighter {
    pub(super) fn pos(&self) -> Pos {
        Pos::new(self.x, self.y)
    }
    /// [V] `onRoute = 0` (`00480000.c:6444`, `:6453`, `:6484`, `:3925`, `:5111`), and clears the route.
    pub(crate) fn drop_route(&mut self) {
        self.path.clear();
        self.route_spent = false;
    }
    pub(super) fn at_target(&self) -> bool {
        (self.x, self.y) == self.target
    }

    /// `BattleUnit_Create`'s `6 < troopType && troopType < 10` is the engine
    /// test — [`crate::fire::is_engine`] — and **a pot of oil is not one of
    /// them**: `FUN_0047A814` puts a spent pot into state **2**, not 15.
    pub fn corpse_frames(&self) -> u16 {
        if crate::fire::is_engine(self.troop) {
            ENGINE_CORPSE_FRAMES
        } else {
            CORPSE_FRAMES
        }
    }
}

