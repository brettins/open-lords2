use super::*;
use crate::county::County;
use crate::happiness::{HAPPINESS_MAX, HAPPINESS_MIN};
use crate::map::CampaignMap;
use crate::tables::Season;
use l2_net::{Quirk, Quirks};

/// **This is a bug and it is reproduced.** `FUN_0044938C` indexes the realm's
/// weapon array with `(countyId & 3) + 1`
/// weapon type at `+0x290`, so which weapon a county finds depends on its
/// *identity* and never on what its blacksmith makes — and type 0, the
/// crossbow, can never be found or embezzled at all. `FUN_00449688`, the
/// *"Corruption"* handler, computes the same index the same way, which is what
/// makes it a shared idiom.
///
/// With the quirk fixed the county's own `weapon_type` (`+0x290`) is used, which
/// is the field both handlers were plainly reaching for, and the crossbow —
/// weapon slot 0, which `(id & 3) + 1` can never produce — becomes findable.
pub fn weapon_slot(county_id: usize, county_weapon_type: usize, quirks: Quirks) -> usize {
    if quirks.reproduces(Quirk::FoundWeaponFollowsCountyId) {
        (county_id & 3) + 1
    } else {
        county_weapon_type.min(crate::tables::WEAPON_TYPE_COUNT - 1)
    }
}

impl EventKind {
    /// Four of the twenty-four are **seasonal**: *Rats*, *Grain found*,
    /// *Plague* and *Wedding fever* each read `g_season` and pick one of four
    /// percentages. Nothing in `docs/kingdom.md` mentioned that, and it is the
    /// difference between a plague adding 20% to a county's deaths in Summer and
    /// 40% in Winter — **of its deaths, not of its people**: `Population_UpdateAll`
    /// takes the population percentage of the season's natural deaths or births
    /// (C169).
    pub fn effect(self, season: Season) -> Effect {
        let by_season = |s: [i32; 4]| s[season.index() as usize - 1];
        match self {
            EventKind::Rats => Effect::GrainPct(by_season([-30, -25, -45, -40])),
            EventKind::MadCows => Effect::HerdPct(-20),
            EventKind::Wolves => Effect::HerdPct(-40),
            EventKind::Plague => Effect::PopulationPct(by_season([-30, -20, -30, -40])),
            EventKind::GrainFound => Effect::GrainPct(by_season([40, 35, 25, 15])),
            EventKind::BadCattle => Effect::HerdPct(-10),
            EventKind::CowBonanza => Effect::HerdPct(25),
            EventKind::WeddingFever => Effect::PopulationPct(by_season([60, 50, 40, 30])),
            EventKind::HealthyEating => Effect::Health { delta: 20, cap: 100 },
            EventKind::MotherNature => Effect::FieldGained,
            EventKind::WeaponsFound => Effect::Weapons(EVENT_WEAPON_UNITS),
            EventKind::Donation => Effect::Gold(500),
            EventKind::Treasure => Effect::Gold(1000),
            EventKind::HolyRelic => Effect::Happiness(5),
            EventKind::Witch => Effect::Happiness(10),
            EventKind::StoneFound => Effect::Stone(100),
            EventKind::Locusts => Effect::FieldLost,
            EventKind::HagsCurse => Effect::Health { delta: -20, cap: 100 },
            EventKind::Fraud => Effect::Gold(-500),
            EventKind::Corruption => Effect::Weapons(-EVENT_WEAPON_UNITS),
            EventKind::NoBull => Effect::HerdPct(HERD_NO_GROWTH),
            EventKind::StopThief => Effect::SuppressTax,
            EventKind::Termites => Effect::Wood(-300),
            EventKind::NoSongs => Effect::Happiness(-7),
        }
    }

    /// *Plague* alone moves the health meter as well as the population. `[V]` —
    /// `FUN_00448F6F` does `meter -= 20; if (meter > 25) meter = 25;
    /// if (meter < 0) meter = 0;`, so a Perfect county drops to Sick in one
    /// season and the clamp, does most of the work.
    pub fn health_side_effect(self) -> Option<Effect> {
        match self {
            EventKind::Plague => Some(Effect::Health { delta: -20, cap: 25 }),
            _ => None,
        }
    }
}

impl EventKind {
    /// The handler's guard. `[V]` — every one of these is the `if` at the top
    /// of the handler, and the failing branch is always the same two writes.
    pub fn guard(self) -> Guard {
        match self {
            EventKind::Rats | EventKind::GrainFound => Guard::Grain(50),
            EventKind::MadCows
            | EventKind::Wolves
            | EventKind::BadCattle
            | EventKind::CowBonanza => Guard::Herd(40),
            EventKind::Plague => Guard::Population(100),
            EventKind::WeddingFever => Guard::Both(&Guard::Population(100), &Guard::Happiness(30)),
            EventKind::HealthyEating => Guard::HealthBelow(81),
            EventKind::HagsCurse => Guard::Both(&Guard::HealthAtLeast(20), &Guard::Herd(20)),
            EventKind::NoBull => Guard::Herd(20),
            EventKind::HolyRelic => Guard::HappinessBelow(96),
            EventKind::Witch => Guard::HappinessBelow(91),
            EventKind::NoSongs => Guard::Happiness(7),
            EventKind::Fraud => Guard::Gold(500),
            EventKind::Termites => Guard::Wood(300),
            EventKind::Corruption => Guard::Weapons(EVENT_WEAPON_UNITS),
            EventKind::StopThief => Guard::TaxShown(10),
            EventKind::MotherNature | EventKind::Locusts => Guard::FieldAvailable,
            EventKind::WeaponsFound
            | EventKind::Donation
            | EventKind::Treasure
            | EventKind::StoneFound => Guard::Always,
        }
    }
}

pub fn guard_passes(
    guard: &Guard,
    county: &County,
    id: usize,
    purse: &RealmPurse,
    quirks: Quirks,
) -> bool {
    match guard {
        Guard::Always => true,
        Guard::Grain(n) => county.grain >= *n,
        Guard::Herd(n) => county.herd >= *n,
        Guard::Population(n) => county.population >= *n,
        Guard::Happiness(n) => county.happiness >= *n,
        Guard::HealthAtLeast(n) => county.health_meter >= *n,
        Guard::HealthBelow(n) => county.health_meter < *n,
        Guard::HappinessBelow(n) => county.happiness < *n,
        Guard::Gold(n) => purse.gold >= *n,
        Guard::Wood(n) => purse.wood >= *n,
        Guard::Weapons(n) => purse.weapons[weapon_slot(id, county.weapon_type, quirks)] >= *n,
        Guard::TaxShown(n) => county.tax_shown >= *n,
        Guard::Both(a, b) => {
            guard_passes(a, county, id, purse, quirks)
                && guard_passes(b, county, id, purse, quirks)
        }
        // Both walks are in [`apply`]: `FUN_0044C77A` and `FUN_0044C80A`.
        Guard::FieldAvailable => true,
    }
}

/// **The flags are set before the handler runs, and a failing guard clears
/// them.** `[V]` — `Event_RollAll` does `eventFired = 1; eventId = <slot>;`
/// *then* dispatches, and every guarded handler's failing branch is the same two
/// writes: `FUN_00448F1F` (*Wolves*) is
/// `if (herd < 0x28) { eventId = 0; eventFired = 0; } else { … }`, and
/// `FUN_0044934A` (*Mother nature*) clears the same pair when its field change
/// could not happen.
pub fn fire(
    county: &mut County,
    id: usize,
    purse: &mut RealmPurse,
    kind: EventKind,
    season: Season,
    quirks: Quirks,
    map: &mut CampaignMap,
) -> bool {
    county.event_fired = true;
    county.event_id = kind.id();
    let mut failed = !guard_passes(&kind.guard(), county, id, purse, quirks);
    if !failed {
        let effect = kind.effect(season);
        failed = !apply(county, id, purse, effect, quirks, map);
    }
    if failed {
        county.event_id = 0;
        county.event_fired = false;
        return false;
    }
    if let Some(extra) = kind.health_side_effect() {
        apply(county, id, purse, extra, quirks, map);
    }
    true
}

fn apply(
    county: &mut County,
    id: usize,
    purse: &mut RealmPurse,
    effect: Effect,
    quirks: Quirks,
    map: &mut CampaignMap,
) -> bool {
    match effect {
        Effect::PopulationPct(p) => county.event_population_pct = p,
        Effect::GrainPct(p) => county.event_grain_pct = p,
        Effect::HerdPct(p) => county.event_herd_pct = p,
        Effect::Health { delta, cap } => {
            // FUN_00448F6F / FUN_004492E7 / FUN_00449575 store the meter only;
            // the band waits for `Health_UpdateAll`, which reads the old one. C273.
            county.health_meter = (county.health_meter + delta).min(cap).max(0);
        }
        Effect::Happiness(d) => {
            // `[D]` B388: ours counts it in `+0x17`; `FUN_00449438`, `FUN_0044949B` and
            // `FUN_00449826` write `+0x0C` alone `[V]`.
            let before = county.happiness;
            county.happiness = crate::math::clamp(before + d, HAPPINESS_MIN, HAPPINESS_MAX);
            county.shown_events += county.happiness - before;
        }
        Effect::Gold(d) => purse.gold += d,
        Effect::Stone(d) => purse.stone += d,
        Effect::Wood(d) => purse.wood += d,
        Effect::Weapons(d) => purse.weapons[weapon_slot(id, county.weapon_type, quirks)] += d,
        Effect::SuppressTax => county.tax_suppressed = true,
        Effect::FieldGained => return restore_waste_field(county, map),
        Effect::FieldLost => return ruin_growing_field(county, map),
    }
    true
}

/// `FUN_0044C77A`, from *Mother nature*'s handler `FUN_0044934A` (`0x0044934A`): the first field
/// slot whose tile is terrain 0 goes to fallow; none, and it returns 0. The counts follow at
/// `County_RecountFieldsAll`. [V] `00440000.c:8491-8509`
fn restore_waste_field(county: &mut County, map: &mut CampaignMap) -> bool {
    let tile = (0..crate::county::MAX_FIELDS)
        .filter_map(|slot| county.field_tile(slot))
        .find(|&tile| map.terrain[tile] == crate::field::terrain::WASTE);
    let Some(tile) = tile else { return false };
    crate::field::paint_tile(county, map, tile, crate::field::terrain::FALLOW);
    true
}

/// `FUN_0044C80A`, from *Locusts*' handler `FUN_00449533` (`0x00449533`): the
/// first of the twenty field slots whose tile is `3 ..= 0x0E` goes to terrain 0
/// (`Terrain_Set(tile, 0, 0)`); none, and it returns 0. The counts follow at
/// `County_RecountFieldsAll` (`0x00469B51`). [D] `00440000.c:8515-8533`
pub fn ruin_growing_field(county: &mut County, map: &mut CampaignMap) -> bool {
    let growing = crate::field::terrain::GRAIN + 1..=crate::field::terrain::GRAIN_LAST;
    let tile = (0..crate::county::MAX_FIELDS)
        .filter_map(|slot| county.field_tile(slot))
        .find(|&tile| growing.contains(&map.terrain[tile]));
    let Some(tile) = tile else { return false };
    crate::field::paint_tile(county, map, tile, 0);
    true
}
