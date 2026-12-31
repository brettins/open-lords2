use super::*;
use crate::county::{County, MAX_COUNTIES};
use crate::free_tile::{open_near, road_near};
use crate::map::CampaignMap;
use crate::mercenary::MercenaryBands;
use crate::realm::{Realm, MAX_REALMS};
use crate::tables::Tables;
use crate::unit::{
    ArmyNames, Unit, UnitKind, Units,
};


/// `FUN_0046733C` — a free tile within five of `(x, y)`, road preferred.
pub fn free_tile_near(map: &CampaignMap, units: &Units, x: u8, y: u8) -> Option<(u8, u8)> {
    free_tile_ring(map, units, x, y).map(|(_, t)| t)
}

/// Map_FindFreeTileNear 0x0046733C returns the ring `local_8` it found the tile on (00460000.c:4870) [V].
pub fn free_tile_ring(map: &CampaignMap, units: &Units, x: u8, y: u8) -> Option<(i32, (u8, u8))> {
    free_tile_ring_within(map, units, x, y, SPLIT_SEARCH_RADIUS)
}

/// [`free_tile_ring`] to `radius` rings instead of the original's five [D].
pub fn free_tile_ring_within(map: &CampaignMap, units: &Units, x: u8, y: u8, radius: i32) -> Option<(i32, (u8, u8))> {
    // A road one ring wider beats open ground (`0x0046D130`) one ring narrower, 00460000.c:4865 [V].
    (1..=radius).find_map(|r| {
        road_near(map, units, (x, y), r + 1).or_else(|| open_near(map, units, (x, y), r)).map(|t| (r, t))
    })
}

/// The gate `FUN_00437AFB` applies before it calls `Army_Split`, on its own.
pub fn refuse_split(
    t: &Tables,
    counties: &[County; MAX_COUNTIES],
    units: &Units,
    basket: &SplitBasket,
    into: SplitInto,
) -> Option<SplitRefusal> {
    let (parent, daughter) = (basket.parent_total(), basket.daughter_total());
    if parent == 0 || daughter == 0 {
        return Some(SplitRefusal::Empty);
    }
    let (min, cap) = match into {
        SplitInto::Field => (crate::tables::ARMY_MIN_MEN, SPLIT_NO_CASTLE_CAP),
        SplitInto::Castle { county, .. } => {
            let c = counties.get(county as usize);
            let room = c.map_or(0, |c| {
                let cap = crate::industry::garrison_cap(t, c.castle_type);
                match units.get(c.garrison_unit()) {
                    Some(g) => cap - g.men,
                    None => cap,
                }
            });
            (0, room)
        }
    };
    if parent < min || daughter < min {
        return Some(SplitRefusal::TooFew);
    }
    if cap < daughter {
        return Some(SplitRefusal::GarrisonFull(cap));
    }
    None
}

/// **`Army_Split` (`0x00437FD7`)** — the daughter army leaves.
///
/// Reproduced
///    the fallback makes it harmless. `[D]`
#[allow(clippy::too_many_arguments)]
pub fn split(
    t: &Tables,
    map: &CampaignMap,
    cost: &crate::map::CostMap,
    counties: &mut [County; MAX_COUNTIES],
    realms: &mut [Realm; MAX_REALMS],
    units: &mut Units,
    names: &mut ArmyNames,
    bands: &mut MercenaryBands,
    army: usize,
    basket: &SplitBasket,
    into: SplitInto,
    year: i32,
    difficulty: u8,
    restore: crate::conquest::Restore,
) -> Result<usize, SplitRefusal> {
    let parent = units.get(army).filter(|u| u.kind == UnitKind::Army).ok_or(SplitRefusal::NotAnArmy)?;
    // `Panel_SplitButton` (`0x004378B3`) tests `+0x153`; `Msg_GarrisonSplitClicked` (`0x004376BB`), the way into a castle, does not [V] C393
    if matches!(into, SplitInto::Field) && parent.moves_used >= 1 {
        return Err(SplitRefusal::AlreadyMoved);
    }
    if let Some(no) = refuse_split(t, counties, units, basket, into) {
        return Err(no);
    }
    let parent = units.get(army).expect("checked just above").clone();
    let (x, y) = free_tile_near(map, units, parent.x, parent.y).ok_or(SplitRefusal::NowhereToStand)?;

    let is_human = realms.get(parent.owner as usize).is_some_and(|r| r.is_human);
    let mut daughter = Unit::new(UnitKind::Army, parent.owner, x, y);
    daughter.needs_destination = true;
    daughter.owner_is_human = is_human;
    daughter.player_driven = true;
    daughter.county = parent.county;
    daughter.year_formed = year;
    daughter.morale = parent.morale;
    daughter.shield = parent.shield;
    daughter.name_index = names.pick(parent.owner);
    daughter.troops = basket.daughter;
    daughter.men = basket.daughter_total();
    daughter.moving = true;
    let id = units.spawn(daughter).ok_or(SplitRefusal::NowhereToStand)?;

    {
        let parent = units.get_mut(army).expect("still there");
        parent.troops = basket.parent;
        parent.men = basket.parent_total();
        parent.moving = true;
        parent.ordered = false;
    }
    // `0x00437FD7` moves a band only when the daughter's slot 7, its men, is not 0 [V] C393
    let leaving = basket.mercenaries.filter(|m| basket.mercenaries_leave && m.men != 0);
    if let Some(band) = leaving {
        if let Some(p) = units.get_mut(army) {
            p.mercenaries = None;
        }
        if let Some(d) = units.get_mut(id) {
            d.mercenaries = Some(band);
        }
        let mut live = bands.band_raw(band.band as usize);
        live.hired_by = id as u16;
        bands.set_band_raw(band.band as usize, live);
    }
    if units.get(army).is_some_and(|u| u.besieging_county != 0) {
        crate::siege::recompute_build_time(units, army);
    }

    match into {
        SplitInto::Field => {
            for slot in [army, id] {
                if let Some(u) = units.get_mut(slot) {
                    u.moves_used += SPLIT_MOVE_COST;
                }
            }
        }
        SplitInto::Castle { tile, .. } => {
            crate::movement::repath(cost, map, units, id, tile, crate::movement::Routing::Direct);
        }
    }
    // `Army_Split` ends here, with no `Wages_ForRealm` (`0x004AD495`) and no `Army_RecountCountyTroops` (`0x004AD6C0`) [V] B342, B341; both counts here are [D] C355
    if !restore.quirks.reproduces(l2_net::Quirk::WagesWaitToBeCounted) {
        crate::unit::refresh_wages(t, units, realms, parent.owner, difficulty);
    }
    if parent.is_garrisoned() && !restore.quirks.reproduces(l2_net::Quirk::SplitGarrisonIsNotCounted) {
        crate::labour::recount_troops(t, units, counties, realms, restore);
    }
    Ok(id)
}
