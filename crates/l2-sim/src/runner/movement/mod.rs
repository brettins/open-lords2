
mod movement;
mod pathfinding;
pub(crate) use movement::NO_MORE_ROUTES;

use super::*;

impl Formation {
    /// The value `BattleUnit_Order` writes into unit `+0x09`, or `None` for
    /// [`Formation::Keep`], which writes nothing.
    pub fn orientation(self) -> Option<u8> {
        match self {
            Formation::Keep => None,
            Formation::Line => Some(0),
            Formation::Column => Some(1),
        }
    }
}

/// The first fighter of a troop type.
#[cfg(test)]
pub(crate) fn of(r: &BattleRunner, troop: Troop) -> usize {
    r.fighters.iter().position(|f| f.troop == troop).unwrap()
}

#[cfg(test)]
pub(crate) fn place(r: &mut BattleRunner, i: usize, x: u8, y: u8) {
    let old = r.fighters[i].y as usize * DIM + r.fighters[i].x as usize;
    if r.occupant[old] == Some(i as u16) {
        r.occupant[old] = None;
    }
    r.fighters[i].x = x;
    r.fighters[i].y = y;
    r.fighters[i].path.clear();
    r.fighters[i].hold = 0;
    r.fighters[i].barred = 0;
    r.occupant[y as usize * DIM + x as usize] = Some(i as u16);
}
