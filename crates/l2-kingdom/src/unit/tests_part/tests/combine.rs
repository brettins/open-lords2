use super::*;
use crate::siege::{start_phase, EngineBuild};

fn world() -> ([County; MAX_COUNTIES], [Realm; MAX_REALMS], ArmyNames) {
    (core::array::from_fn(|_| County::new()), core::array::from_fn(|_| Realm::new()), ArmyNames::new())
}

/// `Army_Combine` (`0x004AA181`) ends `Army_Destroy(from)`, which gives back the absorbed army's
/// name. Its ablation: `destroy` in `combine` replaced by `units.remove(from)`.
#[test]
fn the_absorbed_army_is_destroyed_and_its_name_given_back() {
    let (mut counties, mut realms, mut names) = world();
    let mut units = Units::new();
    let a = units.spawn(army(1, 100)).unwrap();
    let b = units.spawn(army(1, 100)).unwrap();
    units.get_mut(b).unwrap().name_index = names.pick(1);
    let taken = names.counters(1)[units.get(b).unwrap().name_index as usize];
    combine(T, &mut counties, &mut units, &mut realms, &mut names, a, b, 0).unwrap();
    assert!(units.get(b).is_none());
    assert_eq!(names.counters(1)[0], taken - 1, "Army_Destroy's `+0x2D + nameIndex` decrement");
}

/// `0x004AA181`: a merged besieger carries the siege, and the garrison's `+0x19A` is pointed at it,
/// so `Siege_StartPhase` (`0x004A82B9`) keeps it. Its ablation: the `g.besieged_by = into` line.
#[test]
fn a_besieger_merged_into_another_army_keeps_the_siege() {
    let (mut counties, mut realms, mut names) = world();
    let mut units = Units::new();
    let g = units.spawn(army(2, 100)).unwrap();
    crate::station::restore(&mut counties, &mut units, &[(g, 4)]).unwrap();
    let into = units.spawn(army(1, 100)).unwrap();
    let from = units.spawn(army(1, 300)).unwrap();
    units.get_mut(from).unwrap().besieging_county = 4;
    units.get_mut(g).unwrap().besieged_by = from as u8;
    combine(T, &mut counties, &mut units, &mut realms, &mut names, into, from, 0).unwrap();
    assert_eq!(units.get(g).unwrap().besieged_by as usize, into);
    start_phase(&counties, &mut units);
    assert_eq!(units.get(into).unwrap().besieging_county, 4, "still besieging");
    assert_eq!(units.get(g).unwrap().besieged_by as usize, into);
}

/// `0x004AA181` adds the three `+0x182 + e*6` records field by field and runs
/// `Siege_RecomputeBuildTime` (`0x004A80DB`) on a besieger. Its ablation: the engine loop.
#[test]
fn a_merge_adds_the_siege_engine_records() {
    let (mut counties, mut realms, mut names) = world();
    let mut units = Units::new();
    let into = units.spawn(army(1, 100)).unwrap();
    let from = units.spawn(army(1, 100)).unwrap();
    units.get_mut(into).unwrap().besieging_county = 4;
    units.get_mut(into).unwrap().engines[0] = EngineBuild { ordered: 1, percent: 0, work_done: 50 };
    units.get_mut(from).unwrap().engines[0] = EngineBuild { ordered: 1, percent: 0, work_done: 30 };
    combine(T, &mut counties, &mut units, &mut realms, &mut names, into, from, 0).unwrap();
    let u = units.get(into).unwrap();
    assert_eq!((u.engines[0].ordered, u.engines[0].work_done), (2, 80));
    assert!(u.siege_seasons_left > 0, "the build time was recomputed for the merged men");
}
