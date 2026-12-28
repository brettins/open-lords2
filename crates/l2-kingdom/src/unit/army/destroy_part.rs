#![allow(unused_imports)]
use super::*;
use super::unit_impl::*;
use super::units_impl::*;
use super::wages::*;
use super::starvation::*;
use super::combine_part::*;
use super::*;
use crate::county::{County, MAX_COUNTIES};
use crate::mercenary::MercenaryBands;
use crate::realm::{Realm, MAX_REALMS};
use crate::tables::Tables;

/// `Army_Destroy` (`0x004AA039`) — free the slot and put the realm back in
/// order.
///
/// 1. the garrison or siege link is broken, in whichever direction it points;
/// 2. the realm's name counter at `+0x2D + nameIndex` is **decremented by
///    one**;
/// 3. `Unit_Free` (`0x0046F0A9`): `Mercenary_Release` (`0x004AC6FE`), the slot, and
///    `Army_RecountCountyTroops` (`0x004AD6C0`), so a dead army's band is free for hire again (C311) [V];
/// 4. the realm's wage bill is recomputed from what is left.
///
/// > Corrected in the document. `[D]`
#[allow(clippy::too_many_arguments)]
pub fn destroy(
    t: &Tables,
    units: &mut Units,
    counties: &mut [County; MAX_COUNTIES],
    realms: &mut [Realm; MAX_REALMS],
    names: &mut ArmyNames,
    bands: &mut MercenaryBands,
    id: usize,
    difficulty: u8,
    restore: crate::conquest::Restore,
) -> Option<Unit> {
    l2_net::trace!("call", 0x004AA039, "Army_Destroy", unit = id as i64);
    crate::station::detach(counties, units, id);
    let unit = units.get(id)?.clone();
    // #295 [D] `FUN_0046F0A9` opens with `Mercenary_Release` (`00460000.c:9000`): the band's
    // hired-by word goes to 0 (`004a0000.c:5161`).
    bands.release(units, id);
    units.remove(id);
    // #293 [V] `Army_Destroy` (`004a0000.c:4268`) calls `FUN_0046F0A9`, which zeroes the record
    // (`FUN_0046EAD0`), then calls `Army_RecountCountyTroops` (`00460000.c:9003`).
    crate::labour::recount_troops(t, units, counties, realms, restore);
    names.release(unit.owner, unit.name_index);
    refresh_wages(t, units, realms, unit.owner, difficulty);
    Some(unit)
}


