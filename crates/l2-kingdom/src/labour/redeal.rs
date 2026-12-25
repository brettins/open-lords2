use crate::conquest::Restore;
use crate::county::{County, MAX_COUNTIES};
use crate::map::CampaignMap;
use crate::realm::{Realm, MAX_REALMS};
use crate::tables::{Season, Tables, JOB_CATTLE_FARMING, JOB_GRAIN_FARMING};
use crate::unit::Units;
use l2_net::Quirks;

/// `County_RefreshEstimates(county, g_seasonNext)` (`0x004485A5`), with the owner's realm and its blacksmiths' share looked up.
#[allow(clippy::too_many_arguments)]
pub fn estimate(
    t: &Tables,
    counties: &mut [County],
    county_count: usize,
    realms: &[Realm],
    map: &CampaignMap,
    county: usize,
    season_next: Season,
    advanced_farming: bool,
    quirks: Quirks,
) {
    let owner = counties[county].owner;
    let share = crate::industry::weapon_shares(t, counties, county_count, owner);
    let neutral = Realm::new();
    let realm = realms.get(owner as usize).unwrap_or(&neutral);
    crate::field::refresh_estimates(&mut counties[county], map, season_next, t, advanced_farming, realm, share, quirks);
}

/// `Army_RecountCountyTroops` (`0x004AD6C0`): the count, then `Ration_Apply`, `Grain_LabourEstimate` and
/// `Herd_LabourEstimate` on every county, all three handed `g_seasonNext` (`004a0000.c:5649-5653`). `[V]`
pub fn recount_troops(
    t: &Tables,
    units: &Units,
    counties: &mut [County; MAX_COUNTIES],
    realms: &[Realm; MAX_REALMS],
    r: Restore,
) {
    units.recount_county_troops(counties, realms);
    let sowing = crate::ration::Sowing::new(r.season_next, r.advanced_farming).with_quirks(r.quirks);
    for county in counties.iter_mut().take(r.county_count + 1).skip(1) {
        crate::ration::preview(t, county, r.armies_eat, sowing);
        if let Some(grain) = crate::land::grain_labour_estimate(t, county, r.season_next, r.advanced_farming, r.quirks) {
            county.labour_wanted[JOB_GRAIN_FARMING] = grain.wanted;
            county.labour_useful[JOB_GRAIN_FARMING] = grain.useful;
        }
        if county.pop_band != 0 {
            let herd = crate::land::herd_labour_estimate(t, county, r.season_next as u8);
            county.labour_wanted[JOB_CATTLE_FARMING] = herd.wanted;
            county.labour_useful[JOB_CATTLE_FARMING] = herd.useful;
        }
    }
}

/// `Labour_Allocate` (`0x0044F6E7`), `Ration_Apply(county, g_season)` (`0x0044DF5F`) and [`estimate`], in that order:
/// what `Army_Create`, `Army_Disband`, `County_MakeIndependent` and `Game_SetupRealmsAndCounties` run on a county
/// whose people have changed. `[V]` The ration is the preview: `Ration_Apply` leaves `+0x18C`/`+0x190` alone.
pub fn redeal(
    t: &Tables,
    counties: &mut [County; MAX_COUNTIES],
    realms: &[Realm; MAX_REALMS],
    map: &CampaignMap,
    county: usize,
    r: Restore,
) {
    super::allocate(&mut counties[county]);
    crate::ration::preview(t, &mut counties[county], r.armies_eat, r.sowing);
    estimate(t, counties, r.county_count, realms, map, county, r.season_next, r.advanced_farming, r.quirks);
}
