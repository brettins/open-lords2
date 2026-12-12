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
/// 3. every county's troop counts are rebuilt (`FUN_0046F0A9`);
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
) -> Option<Unit> {
    let unit = units.get(id)?.clone();
    if unit.garrison_county == 0 {
        if unit.besieging_county != 0 {
            for (_, other) in units.iter_mut() {
                if other.besieged_by == id as u8 {
                    other.besieged_by = 0;
                }
            }
        }
    } else {
        for (_, other) in units.iter_mut() {
            if other.besieging_county == unit.garrison_county {
                other.besieging_county = 0;
            }
        }
    }
    // #295 [D] `FUN_0046F0A9` opens with `Mercenary_Release` (`00460000.c:9000`): the band's
    // hired-by word goes to 0 (`004a0000.c:5161`).
    bands.release(units, id);
    units.remove(id);
    // #293 [V] `Army_Destroy` (`004a0000.c:4268`) calls `FUN_0046F0A9`, which zeroes the record
    // (`FUN_0046EAD0`), then calls `Army_RecountCountyTroops` (`00460000.c:9003`).
    units.recount_county_troops(counties, realms);
    names.release(unit.owner, unit.name_index);
    refresh_wages(t, units, realms, unit.owner, difficulty);
    Some(unit)
}


