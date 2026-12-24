use super::super::*;

/// `Wages_PayAll` (`0x004ACBD4`) opens with `Armies_ReturnDefences`: a defence still marked when the season turns goes home. Issue #375 [V]. Ablation: the `return_defences` call in `wages_pay`.
#[test]
fn the_season_returns_a_defence_still_standing() {
    let mut k = Kingdom::new(1);
    k.set_county_count(3);
    k.counties[2].population = 100;
    let mut u = crate::unit::Unit::new(crate::unit::UnitKind::Army, 2, 10, 10);
    u.men = 30;
    u.troops[crate::unit::TroopType::Peasant.index()] = 30;
    (u.defence_mark, u.home_county, u.county) = (1, 2, 2);
    let id = k.campaign.units.spawn(u).unwrap();
    k.run_pass(crate::phase::Pass::WagesPay, &mut crate::report::SeasonReport::new());
    assert!(k.campaign.units.get(id).is_none(), "the defence was disbanded");
    assert_eq!(k.counties[2].population, 130, "its men went back into the county");
}
