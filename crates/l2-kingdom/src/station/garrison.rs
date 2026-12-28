use super::{FieldArmy, Garrison, Keep, Posting};
use crate::conquest::{CastleArrival, LeftCastle, Restore, GARRISON_MOVE_COST};
use crate::county::{County, MAX_COUNTIES};
use crate::map::CampaignMap;
use crate::realm::{Realm, MAX_REALMS};
use crate::tables::Tables;
use crate::unit::{ArmyNames, CombineRefusal, Units};

/// `Army_GarrisonApply` (`0x004A79A3`) — **put an army in the castle**.
///
/// ```c
/// /* 0x004A79A3 */
/// sitting = counties[county].garrisonUnit;  unit.needsDestination = 1;
/// if (g_garrisonCap[castleType] < men + sitting.men) { unit.mission = 2; unit.moving = 0; return; }
/// if (sitting == 0) {
///     counties[county].garrisonUnit = unit;  unit.mission = 5;  unit.garrisonCounty = county;
///     unit.x, unit.y = county +0x74, +0x75;  Unit_UnlinkFromTile(unit);
///     unit.pathLen = 0;  unit.moving = 0;  unit.needsDestination = 1;  unit.playerDriven = 1;
///     unit.movesUsed += 5;  unit.destCounty = county;
/// } else Army_Combine(sitting, unit);
/// Army_RecountCountyTroops();
/// ```
///
/// `map` is read only, for the castle tile: `County_FindCastleTile` caches it in county
/// `+0x74`/`+0x75` and [`crate::map::castle_tile`] finds it instead. `Army_Combine` (`0x004AA181`)
/// refusing two bands is [`CastleArrival::TwoMercenaryBands`]; its 0xA7 is the caller's to post.
#[allow(clippy::too_many_arguments)]
pub fn enter(
    t: &Tables,
    map: &CampaignMap,
    counties: &mut [County; MAX_COUNTIES],
    realms: &mut [Realm; MAX_REALMS],
    units: &mut Units,
    names: &mut ArmyNames,
    bands: &mut crate::mercenary::MercenaryBands,
    army: FieldArmy,
    county: u8,
    difficulty: u8,
    restore: Restore,
) -> CastleArrival {
    l2_net::trace!("call", 0x004A79A3, "Army_GarrisonApply", unit = army.unit as i64, county = county as i64);
    let army = army.unit;
    let Some(sitting) = counties.get(county as usize).map(|c| c.keep.unit) else {
        return CastleArrival::NotAnArmy;
    };
    let castle_type = counties[county as usize].castle_type;
    let Some(u) = units.get_mut(army) else { return CastleArrival::NotAnArmy };
    u.needs_destination = true;
    let men = u.men + units.get(sitting).map_or(0, |g| g.men);
    if men > crate::industry::garrison_cap(t, castle_type) {
        return turn_away(units, army);
    }
    let arrival = if sitting == 0 {
        let (x, y) = garrison_tile(map, counties, county);
        let u = units.get_mut(army).expect("checked just above");
        // 0x004A79A3 `g_units[unit].field_0x1a = 5;` — dropped, an AI garrison kept its old mission
        // and Ai_AdvanceArmies marched it out next turn (#59) [V].
        u.mission = crate::ai_army::Mission::GARRISON;
        u.posting = Posting { garrison: county };
        u.x = x;
        u.y = y;
        u.path.clear();
        u.moving = false;
        u.needs_destination = true;
        u.player_driven = true;
        u.moves_used += GARRISON_MOVE_COST;
        u.dest_county = county;
        counties[county as usize].keep = Keep { unit: army };
        CastleArrival::Garrisoned(army)
    } else {
        match crate::unit::combine(t, counties, units, realms, names, bands, sitting, army, difficulty, restore) {
            Ok(_) => CastleArrival::Garrisoned(sitting),
            Err(CombineRefusal::TwoMercenaryBands) => CastleArrival::TwoMercenaryBands,
            Err(_) => CastleArrival::GarrisonFull,
        }
    };
    crate::labour::recount_troops(t, units, counties, realms, restore);
    arrival
}

/// `Army_GarrisonApply`'s over-cap arm (`0x004A79A3`, `004a0000.c:3189`): the army stops and seeks an enemy.
pub fn turn_away(units: &mut Units, army: usize) -> CastleArrival {
    if let Some(u) = units.get_mut(army) {
        u.needs_destination = true;
        u.moving = false;
        u.mission = crate::ai_army::Mission::SEEK_ENEMY;
    }
    CastleArrival::GarrisonFull
}

/// **`FUN_00437535` (`0x00437535`)** — the garrison marches out, from `Army_LeaveCastle`
/// (`0x004374C4`), `County_MakeIndependent` (`0x004AC3C6`) and `FUN_004A60B9`.
///
/// ```c
/// /* 0x00437535 */
/// if (!Map_FindFreeTileNear(unit.x, unit.y)) { Army_Destroy(unit); return; }
/// Unit_UnlinkFromTile(unit);
/// unit.x = g_foundTileX;  unit.y = g_foundTileY;
/// unit.garrisonCounty = 0;  counties[county].garrisonUnit = 0;
/// Unit_LinkToTile(unit);
/// if (unit.besiegedBy && Battle_BeginFromCampaign(unit, unit.besiegedBy))
///     g_battleCounty = county;
/// Army_RecountCountyTroops();
/// ```
///
/// The tile search is `Map_FindFreeTileNear` (`0x0046733C`), [`crate::divide::free_tile_near`].
#[allow(clippy::too_many_arguments)]
pub fn leave(
    t: &Tables,
    map: &CampaignMap,
    counties: &mut [County; MAX_COUNTIES],
    realms: &mut [Realm; MAX_REALMS],
    units: &mut Units,
    names: &mut ArmyNames,
    bands: &mut crate::mercenary::MercenaryBands,
    g: Garrison,
    difficulty: u8,
    restore: Restore,
) -> LeftCastle {
    turn_out(t, map, counties, realms, units, names, bands, g.unit, g.county, true, difficulty, restore)
}

/// `FUN_004A60B9` (`0x004A60B9`) calls `FUN_00437535` on an AI army whose mission is still 5
/// after `County_MakeIndependent` (`0x004AC3C6`) turned it out: it steps to a free tile once more.
/// [D] C311: its `+0x1BC = 0` would clear another army's castle link, so it is not made
/// (docs/bugs.md N310).
#[allow(clippy::too_many_arguments)]
pub(crate) fn step_out(
    t: &Tables,
    map: &CampaignMap,
    counties: &mut [County; MAX_COUNTIES],
    realms: &mut [Realm; MAX_REALMS],
    units: &mut Units,
    names: &mut ArmyNames,
    bands: &mut crate::mercenary::MercenaryBands,
    army: FieldArmy,
    county: u8,
    difficulty: u8,
    restore: Restore,
) -> LeftCastle {
    turn_out(t, map, counties, realms, units, names, bands, army.unit, county, false, difficulty, restore)
}

/// `FUN_00437535` (`0x00437535`); `garrisoned` is the `+0x1BC = 0` write, C311.
#[allow(clippy::too_many_arguments)]
fn turn_out(
    t: &Tables,
    map: &CampaignMap,
    counties: &mut [County; MAX_COUNTIES],
    realms: &mut [Realm; MAX_REALMS],
    units: &mut Units,
    names: &mut ArmyNames,
    bands: &mut crate::mercenary::MercenaryBands,
    unit: usize,
    county: u8,
    garrisoned: bool,
    difficulty: u8,
    restore: Restore,
) -> LeftCastle {
    let Some(u) = units.get(unit) else { return LeftCastle::NotAGarrison };
    let (from, sortie) = (u.tile(), (u.besieged_by != 0).then_some(u.besieged_by as usize));
    let Some((x, y)) = crate::divide::free_tile_near(map, units, from.0, from.1) else {
        crate::unit::destroy(t, units, counties, realms, names, bands, unit, difficulty, restore);
        return LeftCastle::Destroyed;
    };
    if let Some(u) = units.get_mut(unit) {
        u.x = x;
        u.y = y;
        u.posting = Posting::default();
    }
    if garrisoned {
        if let Some(c) = counties.get_mut(county as usize) {
            c.keep = Keep::default();
        }
    }
    crate::movement::link_to_tile(units, unit);
    crate::labour::recount_troops(t, units, counties, realms, restore);
    LeftCastle::Marched { tile: (x, y), sortie }
}

/// `Battle_ReturnToCampaign` (`0x004AB383`) clears `+0x1BC` of a losing garrison and destroys it
/// in the same call. [D] C311: `+0x198` is cleared with it, so no half-link stands while
/// `County_ChangeOwner` (`0x004A72FE`) runs.
pub(crate) fn vacate(counties: &mut [County; MAX_COUNTIES], units: &mut Units, g: Garrison) {
    if let Some(c) = counties.get_mut(g.county as usize) {
        c.keep = Keep::default();
    }
    if let Some(u) = units.get_mut(g.unit) {
        u.posting = Posting::default();
    }
}

/// `Army_Destroy` (`0x004AA039`)'s link half.
///
/// ```c
/// /* 0x004AA039 */
/// if (unit.garrisonCounty == 0) {
///     b = unit.besiegingCounty;
///     if (b) { unit.besiegingCounty = 0; units[counties[b].garrisonUnit].besiegedBy = 0; }
/// } else counties[unit.garrisonCounty].garrisonUnit = 0;
/// ```
pub(crate) fn detach(counties: &mut [County; MAX_COUNTIES], units: &mut Units, id: usize) {
    let Some(u) = units.get_mut(id) else { return };
    if u.posting.garrison != 0 {
        if let Some(c) = counties.get_mut(u.posting.garrison as usize) {
            c.keep = Keep::default();
        }
        return;
    }
    let b = u.besieging_county;
    if b == 0 {
        return;
    }
    u.besieging_county = 0;
    let g = counties.get(b as usize).map_or(0, |c| c.keep.unit());
    if let Some(g) = units.get_mut(g) {
        g.besieged_by = 0;
    }
}

/// County `+0x74`/`+0x75`, which 0x004A79A3 always writes: [`crate::map::castle_tile`]; with no
/// castle terrain, the county anchor [I].
pub(super) fn garrison_tile(map: &CampaignMap, counties: &[County; MAX_COUNTIES], county: u8) -> (u8, u8) {
    crate::map::castle_tile(map, county).map(crate::map::coords).unwrap_or_else(|| {
        counties.get(county as usize).map_or((0, 0), |c| (c.anchor_x, c.anchor_y))
    })
}
