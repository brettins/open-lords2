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
    assert_eq!(bands.get(5).unwrap().hired_by, 0, "the hirer word is cleared");

    bands.advance(&mut counties, 14, Quirks::default());
    assert_ne!(bands.get(5).unwrap().next_county, before.next_county, "and it walks on");
}
