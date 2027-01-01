use super::*;
use crate::tables::{JOB_CASTLE_BUILDING, JOB_WOOD_CUTTING};

/// `Castle_BuildTick` (`0x004508DE`, `00450000.c:349-364`) raises the free garrison, then clears `castleDegraded`
/// and the castle's share. `[V]` Red when ablated: `finish_castle` moved above `raise_free_garrison`.
#[test]
fn a_finished_castle_raises_its_garrison_before_the_builders_leave() {
    let mut k = Kingdom::new(1);
    k.county_count = 1;
    k.options.difficulty = 3;
    k.campaign.map.county = [1; crate::map::MAP_TILES].into();
    k.realms[1].in_play = true;
    let c = &mut k.counties[1];
    c.owner = 1;
    c.population = 2_000;
    c.pop_band = c.compute_pop_band();
    c.happiness = 100;
    let mut store = Realm { wood: 10_000, stone: 10_000, ..Realm::new() };
    assert!(industry::order_castle(&k.tables, c, &mut store, 3, l2_net::Quirks::FAITHFUL));
    c.castle_work_left = 0;
    assert_eq!((c.labour_share[JOB_CASTLE_BUILDING], c.labour_share[JOB_WOOD_CUTTING]), (50, 50));
    k.castle_build_tick(&mut SeasonReport::default());
    let c = &k.counties[1];
    assert_eq!(c.population, 1_850, "150 archers left with the keep");
    assert_eq!((c.castle_degraded, c.labour_share[JOB_CASTLE_BUILDING]), (0, 0));
    assert_eq!(c.labour[JOB_WOOD_CUTTING], 308);
    // #462: `Wages_ForUnit` (`0x004AD52B`), 150 men over 10. Red when ablated: `options.difficulty` in `raise_free_garrison`.
    assert_eq!(k.realms[1].wages, 15);
}

/// `00450000.c:290-308`: both counts are cleared, then taken before the season's work. Ablation: the `+0x4D` clear,
/// or the count moved below `industry::build_tick`.
#[test]
fn a_castle_still_counts_as_building_in_the_season_it_is_finished() {
    let mut k = Kingdom::new(1);
    k.county_count = 1;
    k.realms[1].in_play = true;
    let c = &mut k.counties[1];
    (c.owner, c.castle_type) = (1, 1);
    c.castle_degraded = crate::siege::CASTLE_DEGRADED_BUILDING;
    let counts = |k: &Kingdom| (k.realms[1].castles_building, k.realms[1].score_inputs[crate::tables::SCORE_INPUT_CASTLES]);
    k.castle_build_tick(&mut SeasonReport::default());
    assert_eq!((k.counties[1].castle_degraded, counts(&k)), (0, (1, 0)));
    k.castle_build_tick(&mut SeasonReport::default());
    assert_eq!(counts(&k), (0, 1));
}

/// `LAB_00450cb7` (`00450000.c:304-305`, `:367`): the season that brings the last wood opens the builders' ceiling, and
/// `Labour_AllocateAll` after it deals them. [V] Red when ablated: `refresh_castle` in `castle_build_tick`.
#[test]
fn the_season_that_pays_a_siege_repair_puts_builders_on_it() {
    let mut k = Kingdom::new(1);
    k.county_count = 1;
    k.realms[1].in_play = true;
    k.realms[1].wood = 1_025;
    let c = &mut k.counties[1];
    (c.owner, c.castle_type, c.castle_switch) = (1, 2, true);
    (c.population, c.industry_share) = (1_000, 50);
    let scars = crate::siege::SiegeScars { wall_damage: 2, ..Default::default() };
    assert!(crate::siege::record_castle_damage(c, 1, scars, crate::Quirks::FAITHFUL));
    let season = |k: &mut Kingdom| {
        k.castle_build_tick(&mut SeasonReport::default());
        k.labour_allocate_all();
        let c = &k.counties[1];
        (k.realms[1].wood, c.castle_wood_owed, c.castle_work_left, c.labour[JOB_CASTLE_BUILDING])
    };
    assert_eq!(season(&mut k), (1_005, 0, 30, 30));
    assert_eq!(season(&mut k), (1_005, 0, 0, 0));
    let c = &k.counties[1];
    assert_eq!((c.castle_degraded, c.labour_useful[JOB_CASTLE_BUILDING]), (0, 0));

    // `00450000.c:309`, `to != 0`: an unowned castle under work never reaches `LAB_00450cb7`. Red when ablated: the `if` round `refresh_castle`.
    let c = &mut k.counties[1];
    assert!(crate::siege::record_castle_damage(c, 1, scars, crate::Quirks::FAITHFUL));
    (c.owner, c.castle_wood_owed, c.labour_useful[JOB_CASTLE_BUILDING]) = (0, 0, 7);
    k.castle_build_tick(&mut SeasonReport::default());
    assert_eq!(k.counties[1].labour_useful[JOB_CASTLE_BUILDING], 7);
}
