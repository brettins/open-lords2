use super::*;
use l2_kingdom::conquest::Restore;
use l2_kingdom::county::MAX_COUNTIES;
use l2_kingdom::mercenary::MercenaryBands;
use l2_kingdom::realm::MAX_REALMS;
use l2_kingdom::unit::{combine, ArmyNames, Mercenaries, TroopType, Unit, UnitKind, Units};

const LIVE: Mercenaries = Mercenaries { band: 1, troop: TroopType::Swordsman, men: 50 };
const DEAD: Mercenaries = Mercenaries { band: 2, troop: TroopType::Pikeman, men: 0 };

/// An army with band `coming` merged into one with band `carried` (`0x004AA181`): (into, units, bands).
fn merged(quirks: Quirks, carried: Option<Mercenaries>, coming: Mercenaries) -> (usize, Units, MercenaryBands) {
    let mut counties: [County; MAX_COUNTIES] = core::array::from_fn(|_| County::new());
    let mut realms: [Realm; MAX_REALMS] = core::array::from_fn(|_| Realm::new());
    let mut units = Units::new();
    let mut bands = MercenaryBands::init(14);
    let army = |men| {
        let mut u = Unit::new(UnitKind::Army, 1, 10, 10);
        (u.men, u.troops[TroopType::Peasant.index()]) = (men, men);
        u
    };
    let mut host = army(100);
    host.mercenaries = carried;
    host.men += carried.map_or(0, |m| m.men());
    let into = units.spawn(host).unwrap();
    if let Some(m) = carried {
        let mut b = bands.band_raw(m.band as usize);
        b.hired_by = into as u16;
        bands.set_band_raw(m.band as usize, b);
    }
    let mut hired = army(100);
    hired.mercenaries = Some(coming);
    hired.men += coming.men();
    let from = units.spawn(hired).unwrap();
    let mut b = bands.band_raw(coming.band as usize);
    b.hired_by = from as u16;
    bands.set_band_raw(coming.band as usize, b);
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
    let (into, units, bands) = merged(faithful, None, LIVE);
    assert_eq!(units.get(into).and_then(|u| u.mercenaries).map(|m| m.band), Some(1), "the men stay");
    assert_eq!(bands.band_raw(1).hired_by, 0, "reproduced: the record is free");
    let (into, units, bands) = merged(fixed, None, LIVE);
    assert_eq!(units.get(into).and_then(|u| u.mercenaries).map(|m| m.band), Some(1));
    assert_eq!(bands.band_raw(1).hired_by as usize, into, "fixed: the survivor holds it");
}

/// `0x004AA181` writes the living band over a dead one's id, and nothing frees the dead one's
/// hire record. C393. Its ablation: `bands.release` in `combine`.
#[test]
fn a_dead_band_can_be_hired_again_after_a_merge_only_when_fixed() {
    let (faithful, fixed) = pair(Quirk::MergeFreesMercenaryBand);
    let (into, _, bands) = merged(faithful, Some(DEAD), LIVE);
    assert_eq!(bands.band_raw(2).hired_by as usize, into, "reproduced: never for hire again");
    let (into, units, bands) = merged(fixed, Some(DEAD), LIVE);
    assert_eq!(bands.band_raw(2).hired_by, 0, "fixed: free");
    assert_eq!(units.get(into).and_then(|u| u.mercenaries).map(|m| m.band), Some(1));
}

/// The other way round. C393. Its ablation: in `combine`, `absorbed.mercenary_men() != 0 && fixed`
/// or the `m.men != 0` before `bands.rehire`.
#[test]
fn a_dead_band_joining_a_living_one_is_freed_and_the_living_one_stays() {
    let (faithful, fixed) = pair(Quirk::MergeFreesMercenaryBand);
    for quirks in [faithful, fixed] {
        let (into, units, bands) = merged(quirks, Some(LIVE), DEAD);
        let u = units.get(into).unwrap();
        assert_eq!((u.mercenaries, u.men), (Some(LIVE), 250));
        assert_eq!((bands.band_raw(1).hired_by as usize, bands.band_raw(2).hired_by), (into, 0));
    }
}
