use l2_formats::save::{Save, COUNTY_BASE, COUNTY_STRIDE};
use l2_scenario::Scenario;

/// `Ration_Apply` (`0x0044DF5F`) stores `+0x180 = +0x224 - seed` in season 4; no corpus
/// save holds a seed reserve, so the patch makes one. Issue #3.
/// Ablation: build.rs `c.grain_available = *grain`.
#[test]
fn a_seed_reserve_in_the_saved_grain_available_survives_a_load() {
    let Some(exe) = l2_testkit::executable() else {
        l2_testkit::skip!("no Lords2.exe to take the save layout from");
    };
    let saves = l2_testkit::saves!();
    let f = saves.first().expect("saves! skips when there are none");
    let mut bytes = std::fs::read(&f.path).expect("the save that just opened");

    let county = 1usize;
    let va = COUNTY_BASE + (county * COUNTY_STRIDE) as u32 + 0x180;
    let reserved = f.save.i32_at(va).unwrap() - 40;
    let at = f.save.layout().offset_of(va).expect("+0x180 is inside the county block");
    bytes[at..at + 4].copy_from_slice(&reserved.to_le_bytes());

    let patched = Save::open(&exe, &bytes).expect("the patched save opens");
    let k = Scenario::from_save(&patched)
        .unwrap_or_else(|e| panic!("{}: the import refused: {e}", f.label()))
        .kingdom(1);
    assert_eq!(k.counties[county].grain_available, reserved, "{}", f.label());
    assert_ne!(k.counties[county].grain_available, k.counties[county].grain, "{}", f.label());
}
