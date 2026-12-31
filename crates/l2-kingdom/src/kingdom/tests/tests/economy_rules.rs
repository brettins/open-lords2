//! C392: the season's economy against `Lords2.exe`, one rule a test.

use super::*;
use crate::county::County;
use crate::field::{clear_blight, paint_tile, terrain};
use crate::map::CampaignMap;
use crate::phase::Pass;
use crate::report::SeasonReport;
use crate::tables::*;
use l2_net::{Quirk, Quirks};

fn field(progress: u16) -> (County, CampaignMap, usize) {
    let mut c = County::new();
    let mut map = CampaignMap::default();
    let tile = crate::map::index(10, 10);
    c.set_field_tile(3, Some(tile));
    c.field_progress[3] = progress;
    map.terrain[tile] = terrain::FLOODED;
    (c, map, tile)
}

/// `FUN_0046D9DA` (`0x0046D9DA`). Ablation: `field_progress[slot] = 0` in `paint_tile`.
#[test]
fn a_field_that_goes_to_waste_is_reclaimed_from_nothing() {
    let (mut c, mut map, tile) = field(800);
    clear_blight(&mut c, &mut map);
    assert_eq!((map.terrain[tile], c.field_progress[3]), (terrain::WASTE, 0));

    paint_tile(&mut c, &mut map, tile, terrain::RECLAIM_FIRST);
    c.labour[JOB_FIELD_RECLAMATION] = 10;
    crate::land::reclaim_fields(&Tables::DEFAULT, &mut c, &mut map);
    assert_eq!(c.field_progress[3], 10);
    assert_ne!(map.terrain[tile], terrain::FALLOW, "790 of 800 units are still owed");
}

/// Ablation: `paint_tile` in `movement::destroy_field`.
#[test]
fn a_trampled_field_loses_its_progress_too() {
    let (mut c, mut map, tile) = field(800);
    map.terrain[tile] = terrain::FALLOW;
    crate::movement::destroy_field(&mut c, &mut map, 10, 10);
    assert_eq!(c.field_progress[3], 0);
}

fn smithies(iron: i32) -> Kingdom {
    let mut k = Kingdom::new(1);
    k.set_county_count(3);
    k.realms[1].in_play = true;
    k.realms[1].iron = iron;
    k.realms[1].wood = 100_000;
    for id in 1..=3 {
        let c = &mut k.counties[id];
        c.owner = 1;
        c.population = 2000;
        c.pop_band = 80;
        c.labour[JOB_BLACKSMITH] = 2000;
        c.weapon_type = 2;
        c.industry[Commodity::Weapons.index()].enabled = true;
    }
    k
}

/// `00440000.c:9529-9545`. Ablation: iron over every county before the estimates.
#[test]
fn a_blacksmith_is_planned_before_later_counties_mine() {
    let mut k = smithies(0);
    k.counties[2].labour[JOB_IRON_MINING] = 2000;
    let mine = &mut k.counties[2].industry[Commodity::Iron.index()];
    (mine.enabled, mine.has_resource) = (true, true);
    for c in INDUSTRY_ORDER {
        k.run_pass(Pass::Industry(c), &mut SeasonReport::new());
    }
    assert!(k.realms[1].iron > 0);
    assert_eq!(k.counties[1].labour_useful[JOB_BLACKSMITH], 0, "nothing mined yet");
    assert!(k.counties[2].labour_useful[JOB_BLACKSMITH] > 0);
}

/// `Labour_ToggleIndustryShare` (`0x004502CA`). Ablation: `INDUSTRY_GROUP` in wood-first order.
#[test]
fn equal_jobs_give_the_rounding_leftover_to_the_first_slot() {
    let mut c = County::new();
    c.labour_share = [0, 100, 0, 0, 0, 50, 0, 50];
    crate::labour::toggle_industry_share(&mut c, JOB_IRON_MINING, true);
    assert_eq!(c.labour_share[3..], [0, 34, 33, 0, 33]);
}

/// `Population_UpdateAll` (`0x00449EF3`). Ablation: `left.max(0)`.
#[test]
fn a_county_cannot_be_left_with_fewer_than_no_people() {
    let mut c = County::new();
    c.population = 10;
    c.health_band = 0;
    c.emigrants = 60;
    crate::population::update_one(&Tables::DEFAULT, &mut c, Season::Winter, Quirks::FAITHFUL);
    assert_eq!((c.population, c.pop_band), (0, 1));
}

/// `Population_UpdateAll` (`0x00449EF3`), B16. Ablation: `county.deaths.abs()` in `change_reason`.
#[test]
fn negative_deaths_are_never_the_reason() {
    let mut c = County::new();
    (c.population, c.health_band, c.event_population_pct) = (1, 0, -40);
    crate::population::update_one(&Tables::DEFAULT, &mut c, Season::Winter, Quirks::FAITHFUL);
    assert_eq!((c.deaths, c.population), (-2, 0));
    assert_eq!(c.change_reason, crate::county::ChangeReason::None);
}

/// `0x0044B76E` and `0x0044BB4E`. Ablation: either `as i8`.
#[test]
fn six_counties_at_the_top_rate_wrap_the_tax_term() {
    let run = |quirks: Quirks, happiness: i32| {
        let mut k = Kingdom::new(1);
        k.set_county_count(6);
        k.options.quirks = quirks;
        for id in 1..=6 {
            let c = &mut k.counties[id];
            (c.owner, c.population, c.happiness, c.tax_rate) = (1, 100, happiness, 50);
            crate::tax::recompute_preview(&Tables::DEFAULT, c);
        }
        k.run_pass(Pass::TaxCollect, &mut SeasonReport::new());
        let tax = k.counties[1].d_hap_tax;
        k.run_pass(Pass::HappinessUpdate, &mut SeasonReport::new());
        (tax, k.counties[1].happiness)
    };
    assert_eq!(run(Quirks::FAITHFUL, 4), (121, 100), "5 - 50 - 90 is -135");
    assert_eq!(run(Quirks::FAITHFUL, 50), (121, 0), "171 is -85");
    let mut fixed = Quirks::FAITHFUL;
    fixed.set_reproduced(Quirk::EmpireTaxHappinessWraps, false);
    assert_eq!(run(fixed, 4), (-135, 0));
}

/// `Migration_UpdateAll` (`0x0044A6BA`), second loop. Ablation: take the largest while sending.
#[test]
fn the_largest_inflow_is_read_from_the_list() {
    let run = |quirks: Quirks| {
        let mut c = vec![County::new(); 4];
        for (id, people) in [(1, 200), (2, 2000)] {
            (c[id].owner, c[id].population, c[id].happiness) = (1, people, 20);
            (c[id].neighbours[0], c[id].neighbour_count) = (3, 1);
        }
        (c[3].owner, c[3].population, c[3].happiness) = (1, 500, 90);
        crate::population::migrate_all(&mut c, 3, quirks);
        assert!(c[2].emigrants > c[1].emigrants && c[1].emigrants > 0);
        c[3].largest_inflow_source
    };
    assert_eq!(run(Quirks::FAITHFUL), 1, "B15: the first source fills the list");
    let mut fixed = Quirks::FAITHFUL;
    fixed.set_reproduced(Quirk::InflowListHasNoBreak, false);
    assert_eq!(run(fixed), 2);
}
