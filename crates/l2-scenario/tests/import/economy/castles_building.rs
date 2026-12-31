use l2_formats::save::{REALM_BASE, REALM_STRIDE};

/// Realm `+0x4D`, the count `AI_BuildCastles` (`0x0049EDC7`) reads; no corpus save holds one, so the patch does. C397.
/// Ablation: build.rs `realm.castles_building`.
#[test]
fn the_castles_a_lord_is_building_survive_a_load() {
    let Some(exe) = l2_testkit::executable() else {
        l2_testkit::skip!("no Lords2.exe to take the save layout from");
    };
    let saves = l2_testkit::saves!();
    let f = saves.first().expect("saves! skips when there are none");
    let va = REALM_BASE + 2 * REALM_STRIDE as u32 + 0x4D;
    let bytes = crate::poke(&exe, &std::fs::read(&f.path).expect("the save that just opened"), va, 3);
    let save = crate::Save::open(&exe, &bytes).expect("the patched save opens");
    let k = crate::Scenario::from_save(&save).expect("the patched save imports").kingdom(1);
    assert_eq!(k.realms[2].castles_building, 3, "{}", f.label());
}
