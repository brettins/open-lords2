#![allow(unused_imports)]
use super::*;
use super::unit_impl::*;
use super::units_impl::*;
use super::wages::*;
use super::starvation::*;
use super::combine_part::*;
use super::*;
use crate::county::{County, MAX_COUNTIES};
use crate::realm::{Realm, MAX_REALMS};
use crate::tables::Tables;

/// `Army_Destroy` (`0x004AA039`) — free the slot and put the realm back in
/// order.
///
/// 1. the garrison or siege link is broken, in whichever direction it points;
/// 2. the realm's name counter at `+0x2D + nameIndex` is **decremented by
///    one**;
/// 3. the realm's wage bill is recomputed from what is left.
///
/// Between 2 and 3, `Unit_Free` (`0x0046F0A9`): `Mercenary_Release` (`0x004AC6FE`), the slot, and
/// `Army_RecountCountyTroops` (`0x004AD6C0`), so a dead army's band is free for hire again (CNEW-garrison-lifecycle) [V].
///
/// > Corrected in the document. `[D]`
pub fn destroy(
    t: &Tables,
    counties: &mut [County; MAX_COUNTIES],
    units: &mut Units,
    realms: &mut [Realm; MAX_REALMS],
    names: &mut ArmyNames,
    bands: &mut crate::mercenary::MercenaryBands,
    id: usize,
    difficulty: u8,
) -> Option<Unit> {
    l2_net::trace!("call", 0x004AA039, "Army_Destroy", unit = id as i64);
    crate::station::detach(counties, units, id);
    let unit = units.get(id)?.clone();
    names.release(unit.owner, unit.name_index);
    bands.release(units, id);
    units.remove(id);
    units.recount_county_troops(counties, realms);
    refresh_wages(t, units, realms, unit.owner, difficulty);
    Some(unit)
}


