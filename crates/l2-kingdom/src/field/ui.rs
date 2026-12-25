#![allow(unused_imports)]
use super::*;
use super::operations::*;
use super::tests::*;
use crate::county::{County, MAX_FIELDS};
use crate::map::CampaignMap;
use l2_net::{Quirk, Quirks};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BrushRefusal {
    NotAField,
    /// The tile is blighted this season. `FUN_00438990` masks the hotspot off
    /// for terrain `0x17` and `0x18`, so no menu opens on a ruined field.
    Blighted,
    WrongMenu,
}

/// **`[D]`** — `FUN_00438990`'s test, exactly: terrain `0x17` and `0x18` are
/// excluded before anything else, then `0` or `> 0x18` gets [`WASTE_BRUSHES`]
/// and everything left gets [`FIELD_BRUSHES`].
pub fn menu_for(terrain: u8) -> Option<&'static [FieldType]> {
    if terrain == terrain::FLOODED || terrain == terrain::PARCHED {
        return None;
    }
    if terrain == terrain::WASTE || terrain > terrain::PARCHED {
        Some(&WASTE_BRUSHES)
    } else {
        Some(&FIELD_BRUSHES)
    }
}

/// `Field_SetType` (`0x00438BEC`) — a brush stroke, end to end.
///
/// **`[I]`** on the reading, `[D]` on the shape.
#[allow(clippy::too_many_arguments)]
pub fn set_type(
    counties: &mut [County],
    county_count: usize,
    map: &mut CampaignMap,
    county: usize,
    tile: usize,
    brush: FieldType,
    season_next: crate::tables::Season,
    tables: &crate::tables::Tables,
    advanced_farming: bool,
    realms: &[crate::realm::Realm],
    quirks: Quirks,
) -> Result<(), BrushRefusal> {
    if counties[county].field_slot(tile).is_none() {
        return Err(BrushRefusal::NotAField);
    }
    let menu = menu_for(map.terrain[tile]).ok_or(BrushRefusal::Blighted)?;
    if !menu.contains(&brush) {
        return Err(BrushRefusal::WrongMenu);
    }
    // B294 fixed: the brush keeps a sown field's stage.
    let keep = brush == FieldType::Grain
        && classify(map.terrain[tile]) == FieldType::Grain
        && quirks.is_fixed(Quirk::UnsownFieldLooksSown);
    if !keep {
        paint_tile(map, tile, brush.brush());
    }
    recount_all(counties, county_count, map);
    let on = counties[county].fields_reclaiming != 0;
    crate::labour::toggle_share(
        &mut counties[county],
        crate::tables::JOB_FIELD_RECLAMATION,
        on,
        crate::labour::FARM_GROUP_DIVISOR,
    );
    for _ in 0..2 {
        crate::labour::allocate(&mut counties[county]);
        herd_update_crowding(tables, &mut counties[county], map);
        crate::labour::estimate(
            tables, counties, county_count, realms, map, county, season_next, advanced_farming, quirks,
        );
    }
    Ok(())
}

/// `County_RefreshEstimates` (`0x004485A5`) — **all nine calls.**
pub fn refresh_estimates(
    county: &mut County,
    map: &CampaignMap,
    season_next: crate::tables::Season,
    tables: &crate::tables::Tables,
    advanced_farming: bool,
    realm: &crate::realm::Realm,
    weapon_share: crate::industry::WeaponShare,
    quirks: Quirks,
) {
    use crate::county::LABOUR_NO_FLOOR;
    use crate::tables::JOB_FIELD_RECLAMATION;

    recount(county, map);

    county.labour_wanted[JOB_FIELD_RECLAMATION] = LABOUR_NO_FLOOR;
    county.labour_useful[JOB_FIELD_RECLAMATION] =
        crate::land::reclaim_labour_estimate(tables, county, map);
    // `docs/decisions.md` C129.
    crate::land::reclaim_preview(tables, county, map);

    // `docs/decisions.md` C123, C128, C187: the forecasts move with every reallocation.
    crate::land::grain_estimate(tables, county, season_next, advanced_farming, quirks);
    crate::land::herd_estimate(tables, county, season_next.index());

    for c in crate::tables::INDUSTRY_ESTIMATE_ORDER {
        // **`Industry_LabourEstimate`, loop and tail.** The tail is one
        // function in the original and a second half here for the same reason
        // `grain_preview` is: the search loop answers a question and the tail
        // *writes* four things
        // forecast is the one the sidebar draws. `docs/decisions.md` C123 is
        // the grain case; C136 is this one.
        crate::industry::refresh(tables, county, c, realm, weapon_share, advanced_farming);
    }

    let (wanted, useful) = crate::industry::castle_labour_estimate(tables, county);
    county.labour_wanted[crate::tables::JOB_CASTLE_BUILDING] = wanted;
    county.labour_useful[crate::tables::JOB_CASTLE_BUILDING] = useful;
}

/// **`Herd_UpdateCrowding` (`0x0044D913`) in full** — the crowding level *and*
/// the picture on the ground.
pub fn herd_update_crowding(
    tables: &crate::tables::Tables,
    county: &mut County,
    map: &mut CampaignMap,
) {
    county.herd_crowding = crate::land::herd_crowding(tables, county.herd, county.fields_cattle);
    let graphic = crate::land::herd_graphic(tables, county.herd, county.fields_cattle);
    repaint_range(county, map, graphic, (terrain::PASTURE, terrain::PASTURE_LAST));
}

