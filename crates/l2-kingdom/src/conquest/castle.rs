#![allow(unused_imports)]
use super::*;
use crate::county::{County, MAX_COUNTIES};
use crate::map::CampaignMap;
use crate::realm::{Realm, MAX_REALMS};
use crate::tables::Tables;
use crate::unit::Units;

/// `Unit_ReachCastleBuilding` (`0x004686A0`) — **the fork an army walks into**,
///
/// Two unrelated functions agree on the test — `Map_HoverUnitTarget` offers
/// *"Garrison castle?"* or *"Besiege castle?"* from the same owner comparison —
/// which is what makes it `[V]`.
pub fn reach_castle_building(
    t: &Tables,
    map: &CampaignMap,
    counties: &mut [County; MAX_COUNTIES],
    realms: &[Realm; MAX_REALMS],
    units: &mut Units,
    army: usize,
    county: u8,
    season: u8,
) -> CastleArrival {
    let Some(field) = crate::station::field_army(units, army) else { return CastleArrival::NotAnArmy };
    let owner = units.get(army).map_or(0, |u| u.owner);
    if counties.get(county as usize).map(|c| c.owner) == Some(owner) {
        match crate::station::enter(t, map, counties, realms, units, field, county) {
            Some(slot) => CastleArrival::Garrisoned(slot),
            None => CastleArrival::GarrisonFull,
        }
    } else {
        CastleArrival::Siege(crate::siege::begin_siege(
            t, counties, realms, units, army, county, season,
        ))
    }
}
