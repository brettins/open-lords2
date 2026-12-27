use super::super::*;

/// `Wages_PayAll` (`0x004ACBD4`) opens with `Armies_ReturnDefences`: a defence still marked when the season turns goes home. Issue #375 [V]. Ablation: the `return_defences` call in `wages_pay`.
#[test]
fn the_season_returns_a_defence_still_standing() {
    let mut k = Kingdom::new(1);
    k.set_county_count(3);
    k.counties[2].population = 100;
    (k.season, k.season_next) = (3, 4);
    let c = &mut k.counties[1];
    (c.population, c.grain) = (500, 1_000);
    c.pop_band = c.compute_pop_band();
    c.labour[crate::tables::JOB_GRAIN_FARMING] = 200;
    c.set_field_tile(0, Some(1));
    k.campaign.map.terrain[1] = crate::field::terrain::GRAIN;
    crate::field::recount(&mut k.counties[1], &k.campaign.map);
    let mut u = crate::unit::Unit::new(crate::unit::UnitKind::Army, 2, 10, 10);
    u.men = 30;
    u.troops[crate::unit::TroopType::Peasant.index()] = 30;
    (u.defence_mark, u.home_county, u.county) = (1, 2, 2);
    let id = k.campaign.units.spawn(u).unwrap();
    k.run_pass(crate::phase::Pass::WagesPay, &mut crate::report::SeasonReport::new());
    assert!(k.campaign.units.get(id).is_none(), "the defence was disbanded");
    assert_eq!(k.counties[2].population, 130, "its men went back into the county");
    // `Defence_Disband`'s `Panels_RefreshAll` (`004a0000.c:4843`) prices autumn, not winter's seed, for `Army_Starve` [V].
    // Ablation: `refresh_panels_all` in `wages_pay`.
    assert_eq!(k.counties[1].grain_available, 1_000);
}
