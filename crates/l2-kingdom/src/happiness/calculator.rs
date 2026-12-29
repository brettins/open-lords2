use crate::tables::Tables;

pub fn steady_state(t: &Tables, tax_rate: i32, health_band: u8, ration_level: i32) -> i32 {
    (crate::tax::FREE_TAX_RATE - tax_rate)
        + crate::health::happiness(t, health_band)
        + t.ration_happiness(ration_level)
}
