use super::*;
use l2_kingdom::conquest::LeftCastle;
use l2_kingdom::station;

impl Game {
    /// `Unit_OrderMove` (`0x004A98FE`) through [`l2_kingdom::Kingdom::march`]; only
    /// `Panel_MoveButton` (`0x004371CE`)'s field table `0x004DC560` reaches it, so a garrison has no
    /// door [V]. [D] CNEW-garrison-lifecycle: `MoveUnit` also comes from a peer, so the door is checked here.
    pub fn order_unit_move(&mut self, unit: usize, dest: (u8, u8), merge: usize) -> Option<usize> {
        if !self.is_players_unit(unit) {
            return None;
        }
        let army = station::field_army(&self.kingdom.campaign.units, unit)?;
        self.kingdom.march(army, dest, merge)
    }

    /// **`Army_LeaveCastle` (`0x004374C4`)**, the first button of the garrisoned table
    /// `0x004DC5A8`, which `FUN_00437002` (`0x00437002`) shows only for the player's kind-1 unit
    /// with `+0x198` set [V]. Its body is `FUN_00437535`, [`l2_kingdom::Kingdom::leave_castle`];
    /// under `g_multiplayer` it sends command `0x36`. The sortie is `FUN_00437535`'s tail, raised
    /// by [`crate::turn::raise_sortie`].
    pub fn leave_castle(&mut self, unit: usize) -> LeftCastle {
        if !self.is_players_unit(unit) {
            return LeftCastle::NotAGarrison;
        }
        let Some(g) = station::garrison(&self.kingdom.campaign.units, unit) else {
            return LeftCastle::NotAGarrison;
        };
        let out = self.kingdom.leave_castle(g);
        if let Some(e) = out.sortie(unit, g.county()) {
            crate::turn::raise_sortie(self, e.mover, e.occupant, e.county);
        }
        out
    }
}
