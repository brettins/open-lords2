use super::*;
use crate::mercenary::MercenaryBands;
use l2_net::Quirks;

/// Issue #295. Ablation: `bands.release(units, id)` in `unit::destroy`.
#[test]
fn a_band_whose_army_dies_in_battle_walks_again() {
    let (mut counties, mut realms) = world();
    let mut names = ArmyNames::new();
    let mut units = Units::new();
    let mut bands = MercenaryBands::init(14);
    let a = army(&mut units, 2, false, &[(TroopType::Knight, 100)]);
    let d = army(&mut units, 1, true, &[(TroopType::Peasant, 10)]);
    assert!(bands.hire(&mut units, &mut counties, &mut realms, d, 5));
    let before = *bands.get(5).unwrap();
    assert_eq!(before.hired_by, d as u16);

    let after = return_to_campaign(
        T, &mut counties, &mut realms, &mut units, &mut names, &mut bands,
        Verdict::a_won(a, d), 2, false, false, 1,
        &crate::map::CampaignMap::empty(),
        &mut crate::explore::Explored::new(),
        crate::conquest::Restore::NEUTRAL,
    );
    assert!(after.loser_destroyed);
    assert_eq!(bands.get(5).unwrap().hired_by, 0, "`hired_by` is 0");

    bands.advance(&mut counties, 14, Quirks::default());
    assert_ne!(bands.get(5).unwrap().next_county, before.next_county, "and it walks on");
}

/// #295. Ablation: `bands.release(units, verdict.loser())` in `auto_resolve`.
#[test]
fn a_band_whose_army_loses_the_autocalc_is_free_for_hire() {
    for loser_attacks in [false, true] {
        let (mut counties, mut realms) = world();
        let mut units = Units::new();
        let mut bands = MercenaryBands::init(14);
        let strong = army(&mut units, 2, false, &[(TroopType::Knight, 1000)]);
        let weak = army(&mut units, 1, true, &[(TroopType::Peasant, 10)]);
        assert!(bands.hire(&mut units, &mut counties, &mut realms, weak, 5));
        assert_eq!(bands.get(5).unwrap().hired_by, weak as u16);

        let (a, d) = if loser_attacks { (weak, strong) } else { (strong, weak) };
        let verdict = auto_resolve(&mut units, &mut bands, a, d, None).unwrap();
        assert_eq!(verdict.loser(), weak);
        assert_eq!(bands.get(5).unwrap().hired_by, 0);
        let lost = units.get(weak).unwrap();
        assert_eq!((lost.men, lost.mercenaries.is_none()), (0, true));
    }
}

/// `004a0000.c:4642`: a band at 0 men waits for `Army_Destroy`. Ablation: the `mercenary_men() != 0` test in `auto_resolve`.
#[test]
fn a_band_at_no_men_is_not_released_by_the_autocalc() {
    let (mut counties, mut realms) = world();
    let mut units = Units::new();
    let mut bands = MercenaryBands::init(14);
    let a = army(&mut units, 2, false, &[(TroopType::Knight, 1000)]);
    let d = army(&mut units, 1, true, &[(TroopType::Peasant, 10)]);
    assert!(bands.hire(&mut units, &mut counties, &mut realms, d, 5));
    units.get_mut(d).unwrap().mercenaries.as_mut().unwrap().men = 0;

    auto_resolve(&mut units, &mut bands, a, d, None).unwrap();
    assert_eq!(bands.get(5).unwrap().hired_by, d as u16);
}
