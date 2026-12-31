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
