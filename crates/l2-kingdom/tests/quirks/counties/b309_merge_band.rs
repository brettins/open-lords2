use super::*;
use l2_kingdom::conquest::Restore;
use l2_kingdom::county::MAX_COUNTIES;
use l2_kingdom::mercenary::MercenaryBands;
use l2_kingdom::realm::MAX_REALMS;
use l2_kingdom::unit::{combine, ArmyNames, Mercenaries, TroopType, Unit, UnitKind, Units};

/// Band 1 hired by `from`, merged into an army with none (`0x004AA181`): (into, units, bands).
fn merged(quirks: Quirks) -> (usize, Units, MercenaryBands) {
    let mut counties: [County; MAX_COUNTIES] = core::array::from_fn(|_| County::new());
    let mut realms: [Realm; MAX_REALMS] = core::array::from_fn(|_| Realm::new());
    let mut units = Units::new();
    let mut bands = MercenaryBands::init(14);
    let army = |men| {
        let mut u = Unit::new(UnitKind::Army, 1, 10, 10);
        (u.men, u.troops[TroopType::Peasant.index()]) = (men, men);
        u
    };
    let into = units.spawn(army(100)).unwrap();
    let mut hired = army(100);
    hired.mercenaries = Some(Mercenaries { band: 1, troop: TroopType::Swordsman, men: 50 });
    hired.men += 50;
    let from = units.spawn(hired).unwrap();
    let mut b = bands.band_raw(1);
    b.hired_by = from as u16;
    bands.set_band_raw(1, b);
    combine(T, &mut counties, &mut units, &mut realms, &mut ArmyNames::new(), &mut bands, into, from, 0, Restore { quirks, ..Restore::NEUTRAL })
        .expect("a merge");
    (into, units, bands)
}

/// `Army_Combine` (`0x004AA181`) leaves the band on the absorbed army, and its `Army_Destroy`'s
/// `Mercenary_Release` (`0x004AC6FE`) frees the hire record the survivor now depends on. Fixed,
/// the record names the survivor. Its ablation: `bands.rehire` in `combine`.
#[test]
fn a_merged_band_is_free_for_hire_again_only_unless_fixed() {
    let (faithful, fixed) = pair(Quirk::MergeFreesMercenaryBand);
    let (into, units, bands) = merged(faithful);
    assert_eq!(units.get(into).and_then(|u| u.mercenaries).map(|m| m.band), Some(1), "the men stay");
    assert_eq!(bands.band_raw(1).hired_by, 0, "reproduced: the record is free");
    let (into, units, bands) = merged(fixed);
    assert_eq!(units.get(into).and_then(|u| u.mercenaries).map(|m| m.band), Some(1));
    assert_eq!(bands.band_raw(1).hired_by as usize, into, "fixed: the survivor holds it");
}
