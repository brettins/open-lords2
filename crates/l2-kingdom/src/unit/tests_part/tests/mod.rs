
mod slots;
pub use slots::*;
mod recount;
pub use recount::*;
mod combine;

use super::*;
use crate::tables::Tables;

const T: &Tables = &Tables::DEFAULT;

fn army(owner: u8, men: i32) -> Unit {
    let mut u = Unit::new(UnitKind::Army, owner, 10, 10);
    u.men = men;
    u.troops[TroopType::Peasant.index()] = men;
    u
}

/// `Army_Combine` (`0x004AA181`) with a bare kingdom around the two armies.
fn merge(units: &mut Units, into: usize, from: usize) -> Result<i32, CombineRefusal> {
    let mut counties: [County; MAX_COUNTIES] = core::array::from_fn(|_| County::new());
    let mut realms: [Realm; MAX_REALMS] = core::array::from_fn(|_| Realm::new());
    combine(T, &mut counties, units, &mut realms, &mut ArmyNames::new(), &mut crate::mercenary::MercenaryBands::none(), into, from, 0, crate::conquest::Restore::NEUTRAL)
}
