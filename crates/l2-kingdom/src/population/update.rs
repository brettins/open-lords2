use super::*;
use crate::county::{ChangeReason, County, CHANGE_REASON_MIN_PCT};
use crate::math::{pct, pct_of};
use crate::tables::{Season, Tables};
use l2_net::{Quirk, Quirks};

pub fn update_one(t: &Tables, county: &mut County, season: Season, quirks: Quirks) {
    county.pop_last = county.population;

    let cap = pct(county.population, t.event.population_cap_pct);
    let base = t.birth_rate(county.population);
    let death = t.health[(county.health_band as usize).min(t.health.len() - 1)].death_rate
        + t.season[season.index() as usize].death_rate;
    let factor = t.happiness_birth_factor(county.happiness);
    // `local_c` in the decompilation: the ladder's rate **already scaled by
    // happiness**. It is this, not the ladder's own `base`, that both tests
    // below compare — `if ((births == 0) && (local_c != 0))` and
    // `if (local_c < iVar3)` — and C170 is the season of births
    // and deaths we got one wrong in either direction by comparing `base`.
    let rate = pct(base, factor);

    let mut births = pct(county.population, rate);
    let mut deaths = pct(county.population, death);

    if births == 0 && rate != 0 {
        births = 1;
    }
    if deaths == 0 && death != 0 {
        deaths = 1;
    }
    if county.health_band == 0 {
        deaths += 2;
    }
    if rate < death {
        deaths += 1;
    } else {
        births += 1;
    }

    // The random-event swing — `Population_UpdateAll` (`0x00449EF3`), the
    // eighteen lines after the `+1` above. Only two handlers write `+0x1FB`:
    //
    // *Plague* (`FUN_00448F6F`, −20 … −40) and *Wedding fever* (`FUN_004491F0`,
    // +30 … +60). `[V]` — every write to the byte in the binary is one of those
    // eight or one of the two clears.
    //
    // **A percentage of the deaths or the births, not of the county.** This
    // read `Pct(population, pct)` until C169, which made a Winter
    // plague on 1,000 people in health band 2 at happiness 50 kill 200 extra
    //
    // ```c
    // county.+0x2F8 = 0;
    // if (pct < 0)      county.+0x2F8 = Pct(deaths, -pct) + 10;
    // else if (pct > 0) county.+0x2F8 = Pct(births,  pct) + 10;
    // if (cap < county.+0x2F8) county.+0x2F8 = cap;
    // if (pct < 0) deaths += county.+0x2F8; else if (pct > 0) births += county.+0x2F8;
    // ```
    let p = county.event_population_pct;
    // B104: fixed, the figure stays for the letter `Event_Post` (`0x00448D7E`) has yet to show. `event_fired` stays up after
    // it in ours (`Game::event_posted`), so the figure lasts until the county's next event; only that letter prints it.
    if p != 0 || !county.event_fired || quirks.reproduces(Quirk::WaitingLetterLosesItsNumber) {
        county.event_population_swing = 0;
    }
    if p < 0 {
        county.event_population_swing = pct(deaths, -p) + EVENT_SWING_FLOOR;
    } else if p > 0 {
        county.event_population_swing = pct(births, p) + EVENT_SWING_FLOOR;
    }
    if p != 0 && cap < county.event_population_swing {
        county.event_population_swing = cap;
    }
    if p < 0 {
        deaths += county.event_population_swing;
    } else if p > 0 {
        births += county.event_population_swing;
    }
    county.event_population_pct = 0;

    county.population += births - deaths;
    if county.population < 1 {
        births = 0;
        deaths = if quirks.reproduces(Quirk::ExtinctCountyRecordsNegativeDeaths) {
            county.population
        } else {
            county.pop_last
        };
        county.population = 0;
    }

    county.army = 0;

    county.population -= county.emigrants;
    county.population += county.immigrants;
    // `Population_UpdateAll` (`0x00449EF3`) stores 0 for `population < 1` after the percentage, which reads `left`. `[V]`
    let left = county.population;
    county.population = left.max(0);

    county.births = births;
    county.deaths = deaths;
    county.pop_band = county.compute_pop_band();
    // `PctOf` (`0x00404DC1`), `00440000.c:7378`-`7383` [V]
    county.pop_change_pct = pct_of((left - county.pop_last).abs(), county.pop_last);
    county.change_reason = change_reason(county);
}

/// `L2.eng` group 65's *"Births / Deaths / Emigration / Immigration"* line,
/// suppressed below a 6% change (`docs/kingdom.md` §1.2, county `+0x5B`).
///
/// `Population_UpdateAll` (`0x00449EF3`) takes the strictly largest in this order. B16's negative
/// deaths therefore never win. `[V]`
fn change_reason(county: &County) -> ChangeReason {
    if county.pop_change_pct < CHANGE_REASON_MIN_PCT {
        return ChangeReason::None;
    }
    let candidates = [
        (county.births, ChangeReason::Births),
        (county.deaths, ChangeReason::Deaths),
        (county.emigrants, ChangeReason::Emigration),
        (county.immigrants, ChangeReason::Immigration),
    ];
    let mut best = ChangeReason::None;
    let mut best_size = 0;
    for (size, reason) in candidates {
        if size > best_size {
            best_size = size;
            best = reason;
        }
    }
    best
}

pub fn update_all(
    t: &Tables,
    counties: &mut [County],
    county_count: usize,
    season: Season,
    quirks: Quirks,
) {
    for id in 1..=county_count {
        update_one(t, &mut counties[id], season, quirks);
    }
}
