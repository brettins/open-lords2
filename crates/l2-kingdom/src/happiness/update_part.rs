use super::*;
use crate::county::County;
use crate::math::clamp;
use l2_net::{Quirk, Quirks};

///.
pub fn decay_levy_surcharge(county: &mut County) {
    if county.levy_surcharge != 0 {
        county.levy_surcharge -= LEVY_SURCHARGE_DECAY;
    }
}

pub fn update(county: &mut County, owner_is_human: bool, turn_count: u32, quirks: Quirks) {
    decay_levy_surcharge(county);
    // `[D]` B388: `0x0044BAEA` copies `+0x0C` with the event already in it, then zeroes `+0x17`.
    county.happiness_last = county.happiness - county.shown_events;
    county.happiness += county.d_hap_tax + county.d_hap_health + county.d_hap_ration;
    if quirks.reproduces(Quirk::EmpireTaxHappinessWraps) {
        // B4: `+0x0C` is a signed byte at each of the three adds, `0x0044BB4E`, `0x0044BB79`, `0x0044BBA4`. `[V]`
        county.happiness = county.happiness as i8 as i32;
    }

    county.shown_tax = county.d_hap_tax;
    county.shown_health = county.d_hap_health;
    county.shown_ration = county.d_hap_ration;
    county.shown_army = 0;
    county.shown_ale = 0;
    // **And the ale allowance itself.** `Happiness_UpdateAll` clears `+0x219`
    // in the same breath as the display field beside it, which makes the five
    // points a seasonal allowance.
    //
    // `docs/kingdom.md` §7.6, `docs/mechanics.md` and `docs/symbols.json` all
    // claimed. Reading the reset off the wrong line for a whole subsystem is
    // C53; the line is here.
    county.ale_happiness_given = 0;

    // `Happiness_UpdateAll` (`0x0044BAEA`) asks `isHuman` alone, and realm 0 is not. `[V]`
    if county.population == 0 && !owner_is_human {
        county.happiness = EMPTY_AI_COUNTY_HAPPINESS;
        county.shown_events = EMPTY_AI_COUNTY_HAPPINESS;
    }
    if county.happiness < UNOWNED_BONUS_THRESHOLD && county.is_unowned() {
        county.happiness += UNOWNED_BONUS;
        county.shown_events = UNOWNED_BONUS;
    }

    county.happiness = clamp(county.happiness, HAPPINESS_MIN, HAPPINESS_MAX);
    county.happiness_sum += county.happiness;
    county.happiness_avg = if turn_count == 0 {
        county.happiness
    } else {
        county.happiness_sum / turn_count as i32
    };
}
