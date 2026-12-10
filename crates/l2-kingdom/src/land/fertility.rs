use super::*;

/// `Fertility_Update` (`0x0044BFD5`).
pub fn update_fertility(county: &mut County, advanced_farming: bool) {
    county.fertility +=
        FERTILITY_PER_FALLOW * county.fields_fallow - FERTILITY_PER_GRAIN * county.fields_grain;
    county.fertility = clamp(county.fertility, FERTILITY_MIN, FERTILITY_MAX);
    if !advanced_farming {
        county.fertility = 0;
    }
}

/// `Grain_FieldShare` (`0x0044D281`) — **scale a standing crop by the grain
/// fields still standing.** B275 fixed: the divisor is `+0x206`, as lords2-hd's
/// `WheatFix`.
pub fn field_share(county: &County, crop: i32, quirks: Quirks) -> i32 {
    let base = if quirks.is_fixed(Quirk::LostFieldCutsCropAgain) {
        county.fields_grain_standing
    } else {
        county.fields_grain_sown
    };
    if county.fields_grain < base {
        pct(crop, crate::math::pct_of(county.fields_grain, base))
    } else {
        crop
    }
}

/// `FUN_0044D303` — **fertility, at half strength, once per growing season.**
pub fn fertility_bonus(county: &County, crop: i32) -> i32 {
    crop + pct(crop, county.fertility / 2)
}

