use super::garrison::garrison_tile;
use super::{Keep, Posting};
use crate::ai_army::Mission;
use crate::county::{County, MAX_COUNTIES};
use crate::map::CampaignMap;
use crate::realm::{Realm, MAX_REALMS};
use crate::unit::{UnitKind, Units};

/// [D] ours, C311: a save from before kingdom `VERSION` 39 loads with its castle link made whole,
/// not refused (C239, #214). The #59 rule: a garrison with `+0x1A = 5` and no path is kept where
/// it stands, since an imported one keeps the original's `+0x74`/`+0x75`; any other on its castle
/// tile gets `0x004A79A3`'s `+0x1A = 5` and no path; one off it, or not an army, loses `+0x198`,
/// as `FUN_00437535` (`0x00437535`) leaves it. Every `+0x1BC` is then derived from the postings, the army the
/// castle named first; a second claimant loses its posting.
pub(crate) fn mend(
    map: &CampaignMap,
    counties: &mut [County; MAX_COUNTIES],
    realms: &[Realm; MAX_REALMS],
    units: &mut Units,
) {
    let posted: Vec<(usize, u8)> =
        units.iter().filter(|(_, u)| u.posting.garrison != 0).map(|(id, u)| (id, u.posting.garrison)).collect();
    let mut unposted = false;
    for &(id, county) in &posted {
        let tile = ((county as usize) < MAX_COUNTIES).then(|| garrison_tile(map, counties, county));
        let Some(u) = units.get_mut(id) else { continue };
        let settled = u.mission == Mission::GARRISON && u.path.is_empty();
        if u.kind != UnitKind::Army || tile.is_none() || (!settled && tile != Some(u.tile())) {
            u.posting = Posting::default();
            unposted = true;
        } else if !settled {
            u.mission = Mission::GARRISON;
            u.path.clear();
            u.moving = false;
        }
    }

    let named: Vec<usize> = counties.iter().map(|c| c.keep.unit).collect();
    for c in counties.iter_mut().skip(1) {
        c.keep = Keep::default();
    }
    let mut claims: Vec<(usize, u8)> =
        units.iter().filter(|(_, u)| u.posting.garrison != 0).map(|(id, u)| (id, u.posting.garrison)).collect();
    claims.sort_by_key(|&(id, county)| (named[county as usize] != id, id));
    for (id, county) in claims {
        let c = &mut counties[county as usize];
        if c.keep.unit == 0 {
            c.keep = Keep { unit: id };
        } else if let Some(u) = units.get_mut(id) {
            u.posting = Posting::default();
            unposted = true;
        }
    }
    // `Army_RecountCountyTroops` (`0x004AD6C0`): a garrison is not counted; an army turned out is.
    if unposted {
        units.recount_county_troops(counties, realms);
    }
}
