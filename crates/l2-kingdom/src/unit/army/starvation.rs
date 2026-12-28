#![allow(unused_imports)]
use super::*;
use super::unit_impl::*;
use super::units_impl::*;
use super::wages::*;
use super::combine_part::*;
use super::destroy_part::*;
use super::*;
use crate::county::{County, MAX_COUNTIES};
use crate::realm::{Realm, MAX_REALMS};
use crate::tables::Tables;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Starvation {
    Fed,
    Warned,
    Deserted { lost: i32 },
    Perished,
}

/// `Army_Starve` (`0x004ACE5E`), once a season, from inside `Wages_PayAll` and
/// **before** anyone is paid — so an army can desert from hunger and be billed
/// the reduced wage in the same season.
///
/// Four things worth pinning down, all `[D]`:
///
/// `restore.armies_eat` is `g_optArmiesEat`, `L2.eng` group 50 index 2 — the advanced
/// option the game itself calls *"Army foraging"*, and it is **off in the
/// shipped save**
///
/// The fifth season is `Msg_Enqueue(…, 0x118, …); Army_Destroy(unit);` inside the loop, so the
/// dead army's siege link, name and wages go the way every other army's do (C311) [V].
#[allow(clippy::too_many_arguments)]
pub fn starve(
    t: &Tables,
    counties: &mut [County; MAX_COUNTIES],
    units: &mut Units,
    realms: &mut [Realm; MAX_REALMS],
    names: &mut ArmyNames,
    bands: &mut crate::mercenary::MercenaryBands,
    difficulty: u8,
    restore: crate::conquest::Restore,
    out: &mut Vec<crate::report::Message>,
) -> Vec<(usize, Starvation)> {
    let ids: Vec<usize> = units
        .iter()
        .filter(|(_, u)| u.kind == UnitKind::Army && u.owner != 0)
        .map(|(i, _)| i)
        .collect();
    let mut outcomes = Vec::new();

    for id in ids {
        let Some(u) = units.get(id) else { continue };
        let (county_id, men, garrisoned, realm) = (u.county, u.men, u.is_garrisoned(), u.owner);
        let food = counties
            .get(county_id as usize)
            .map_or(0, |c| crate::ration::food_available(t, c));

        let fed = !restore.armies_eat || men < food || garrisoned;
        let u = units.get_mut(id).expect("still there");
        if fed {
            u.starvation = 0;
            outcomes.push((id, Starvation::Fed));
            continue;
        }
        u.starvation += 1;
        let stage = u.starvation;
        if stage == 1 {
            out.push(crate::report::Message::ArmyStarving { realm, unit: id, county: county_id, stage });
            outcomes.push((id, Starvation::Warned));
        } else if stage < crate::tables::STARVATION_LIMIT {
            let lost = u.desert();
            out.push(crate::report::Message::ArmyStarving { realm, unit: id, county: county_id, stage });
            outcomes.push((id, Starvation::Deserted { lost }));
        } else {
            out.push(crate::report::Message::ArmyStarving { realm, unit: id, county: county_id, stage });
            outcomes.push((id, Starvation::Perished));
            destroy(t, units, counties, realms, names, bands, id, difficulty, restore);
        }
    }
    outcomes
}

