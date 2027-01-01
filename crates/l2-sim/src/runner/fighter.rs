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
    /// `BattleMan_NextPathDir` (`0x00491A34`, `00490000.c:814`) spends the waypoint when it is chosen, before
    /// `BattleMan_TryStepDir` answers a step or a wall [V]; `onRoute` stays set until its next 8 [I]
    pub(crate) fn spend_waypoint(&mut self) {
        if self.path.pop().is_some() {
            self.route_spent = self.path.is_empty();
        }
    }
    pub(super) fn at_target(&self) -> bool {
        (self.x, self.y) == self.target
    }
}

