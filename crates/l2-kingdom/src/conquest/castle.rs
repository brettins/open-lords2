#![allow(unused_imports)]
use super::*;
use crate::county::{County, MAX_COUNTIES};
use crate::map::CampaignMap;
use crate::realm::{Realm, MAX_REALMS};
use crate::tables::Tables;
use crate::unit::{ArmyNames, Units};

/// `Unit_ReachCastleBuilding` (`0x004686A0`) — **the fork an army walks into**,
///
/// Two unrelated functions agree on the test — `Map_HoverUnitTarget` offers
/// *"Garrison castle?"* or *"Besiege castle?"* from the same owner comparison —
/// which is what makes it `[V]`.
#[allow(clippy::too_many_arguments)]
pub fn reach_castle_building(
    t: &Tables,
    map: &CampaignMap,
    counties: &mut [County; MAX_COUNTIES],
    realms: &mut [Realm; MAX_REALMS],
    units: &mut Units,
    names: &mut ArmyNames,
    bands: &mut crate::mercenary::MercenaryBands,
    army: usize,
    county: u8,
    season: u8,
    difficulty: u8,
    restore: Restore,
) -> CastleArrival {
    let Some(field) = crate::station::field_army(units, army) else { return CastleArrival::NotAnArmy };
    let owner = units.get(army).map_or(0, |u| u.owner);
    if counties.get(county as usize).map(|c| c.owner) == Some(owner) {
        // B276 fixed: the Readme's besieged-castle rule, which only `MoveOrder_ConfirmGarrison` (0x004A9372) enforces.
        if restore.quirks.is_fixed(l2_net::Quirk::BesiegedCastleTakesArmies)
            && crate::siege::garrison_is_besieged(counties, units, county)
        {
            return crate::station::turn_away(units, field.unit());
        }
        crate::station::enter(t, map, counties, realms, units, names, bands, field, county, difficulty, restore)
    } else {
        CastleArrival::Siege(crate::siege::begin_siege(
            t, counties, realms, units, army, county, season,
        ))
    }
}
