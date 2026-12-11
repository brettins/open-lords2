//! Issue #5: `Tax_SumEmpireHappiness` (`0x0044B99A`) sums the stored `+0x16`
//! (`0x0044BA0D`), and only `Tax_RecomputePreview` (`0x0044B80B`) writes it.

use crate::kingdom::Kingdom;
use crate::phase::Pass;
use crate::report::SeasonReport;
use l2_net::Quirks;

fn one_county_realm(rate: i32, stored: i32) -> Kingdom {
    let mut k = Kingdom::new(5);
    k.set_county_count(1);
    k.realms[1].in_play = true;
    let c = &mut k.counties[1];
    c.owner = 1;
    c.population = 1000;
    c.tax_rate = rate;
    c.tax_hap_other = stored;
    k
}

/// The issue's four player-county saves: `+0xB9` moved with no recompute, as
/// `AI_SetTaxRates` (`0x0049D638`) does. Ablation: summing
/// `empire_contribution(rate)` in `sum_empire_happiness` gives −22 and −60 on
/// the stale rows.
#[test]
fn a_rate_moved_without_a_recompute_collects_with_its_old_empire_term() {
    for (rate, stored, d_hap_tax) in [(25, 0, -20), (25, -2, -22), (50, 0, -45), (50, -15, -60)] {
        let mut k = one_county_realm(rate, stored);
        k.run_pass(Pass::TaxCollect, &mut SeasonReport::new());
        assert_eq!(k.counties[1].d_hap_tax, d_hap_tax, "rate {rate}, stored {stored}");
        assert_eq!(k.counties[1].tax_hap_other, stored, "Tax_CollectAll writes no +0x16");
    }
}

/// `Panels_RefreshAll` (`0x00448593`) → `Tax_RecomputePreview` → `0x0044B988`.
/// Ablation: dropping the sum from `tax::recompute` leaves realm `+0x28` at 0.
#[test]
fn the_end_of_season_refresh_rewrites_the_stored_term_and_the_realm_sum() {
    let mut k = one_county_realm(50, 0);
    k.run_pass(Pass::RefreshEstimates, &mut SeasonReport::new());
    assert_eq!(k.counties[1].tax_hap_other, -15);
    assert_eq!(k.realms[1].tax_hap_empire, -15);
}

/// `Tax_CollectAll` reads realm `+0x28` at `0x0044B751`, before the
/// `owner == 0` test at `0x0044B775`, so an unowned county collects with realm
/// 0's sum. Ablation: `empire = 0` for owner 0 gives 5.
#[test]
fn an_unowned_county_collects_with_realm_zeros_sum() {
    let mut k = Kingdom::new(5);
    k.set_county_count(2);
    for id in 1..=2 {
        k.counties[id].owner = 0;
        k.counties[id].population = 1000;
    }
    k.counties[1].tax_rate = 10;
    k.counties[1].tax_hap_other = -15;
    k.run_pass(Pass::TaxCollect, &mut SeasonReport::new());
    assert_eq!(k.counties[2].d_hap_tax, 5 - 15);
}

/// `County_MakeIndependent` (`0x004AC462`) recomputes, and the sum is realm 0's.
#[test]
fn independence_recomputes_the_stored_term() {
    let mut k = one_county_realm(50, 0);
    k.make_county_independent(1);
    assert_eq!(k.counties[1].tax_hap_other, -15);
    assert_eq!(k.realms[0].tax_hap_empire, -15);
}

/// `Castle_Order` (`0x00436FF5`) recomputes; `AI_BuildCastles` sums for the realm.
#[test]
fn an_ai_castle_order_recomputes_the_stored_term() {
    let mut k = one_county_realm(50, 0);
    k.counties[1].population = 5000;
    k.realms[1].lord = 1;
    k.realms[1].gold = 100_000;
    let started = crate::ai::build_castles(
        &k.tables,
        &mut k.counties,
        1,
        &mut k.realms,
        1,
        Quirks::FAITHFUL,
    );
    assert_eq!(started, vec![1], "the fixture must order a castle");
    assert_eq!(k.counties[1].tax_hap_other, -15);
    assert_eq!(k.realms[1].tax_hap_empire, -15);
}
