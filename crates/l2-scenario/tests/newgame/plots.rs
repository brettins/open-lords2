//! Castle plots short of four tiles and counties with 3 or 5 dwelling plots, `County_FindCastleTile` 0x00468121 `[V]` (#49).

use super::*;
use l2_formats::l2map::L2Map;
use l2_formats::maps::{Plane, MapSlot, PLANE_DIM, PLANE_LEN, SLOT_LEN};
use l2_kingdom::map::{flags, MAP_TILES};
use l2_scenario::newgame::{self, MapWorld};

const SETTLEMENT: u8 = flags::SETTLEMENT;

fn tile(x: usize, y: usize) -> usize {
    y * PLANE_DIM + x
}

fn put(buf: &mut [u8], plane: Plane, x: usize, y: usize, v: u8) {
    buf[plane as usize * PLANE_LEN + y * PLANE_DIM + x] = v;
}

fn county_with(castle: &[(usize, usize)], plots: usize) -> Vec<u8> {
    let mut buf = vec![0u8; SLOT_LEN];
    for y in 0..PLANE_DIM {
        for x in 0..PLANE_DIM {
            put(&mut buf, Plane::County, x, y, 1);
        }
    }
    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        put(&mut buf, Plane::Flags, 10 + dx, 10 + dy, flags::CASTLE);
    }
    put(&mut buf, Plane::Marker, 10, 10, 1);
    for &(x, y) in castle {
        put(&mut buf, Plane::Flags, x, y, SETTLEMENT);
    }
    for i in 0..plots {
        put(&mut buf, Plane::Flags, 40 + i, 40, flags::PLOT);
    }
    buf
}

fn built(buf: &[u8]) -> MapWorld {
    let set = MapSet::parse(buf).unwrap();
    newgame::build(&set.slot(0).unwrap(), &NewGame::default()).unwrap()
}

/// Line ablation: `find_castle_tile`'s final `(0, first.map_or(anchor, …))` returning `(0, anchor)` turns red.
#[test]
fn a_plot_of_three_tiles_has_no_castle_tile_but_keeps_its_first_tile_as_the_castle_position() {
    let w = built(&county_with(&[(20, 20), (21, 20), (21, 21)], 4));
    assert_eq!(w.castle_tile[1], 0);
    assert_eq!(w.castle[1], (20, 20));
    for (x, y) in [(20, 20), (21, 20), (21, 21)] {
        assert_eq!(w.tiles.content[tile(x, y)], 0x14, "the stamp stays on the three tiles");
    }
}

/// Line ablation: replacing `anchor` by `(0, 0)` in that same final line turns red.
#[test]
fn a_county_with_no_castle_tile_at_all_puts_its_castle_position_on_the_town() {
    let w = built(&county_with(&[], 4));
    assert_eq!(w.castle_tile[1], 0);
    assert_eq!(w.castle[1], w.anchor[1]);
}

/// Line ablation: removing the `if n < plots.len()` guard in `find_dwelling_plots` turns the five-plot half red.
#[test]
fn three_dwelling_plots_leave_the_fourth_slot_at_tile_zero_and_five_keep_four() {
    let three = built(&county_with(&[(20, 20), (21, 20), (20, 21), (21, 21)], 3));
    assert_eq!(three.dwelling_plots[1], [tile(40, 40), tile(41, 40), tile(42, 40), 0]);
    let five = built(&county_with(&[(20, 20), (21, 20), (20, 21), (21, 21)], 5));
    assert_eq!(five.dwelling_plots[1], [tile(40, 40), tile(41, 40), tile(42, 40), tile(43, 40)]);
    assert_eq!(five.tiles.flags[tile(44, 40)] & flags::PLOT, flags::PLOT, "the fifth stays a plot");
}

fn fixture(name: &str) -> Option<Vec<u8>> {
    std::fs::read(l2_testkit::fixtures_dir()?.join("l2map").join(name)).ok()
}

fn world_of(slot: &MapSlot) -> MapWorld {
    newgame::build(slot, &NewGame::default()).unwrap()
}

fn plots(w: &MapWorld, county: usize) -> usize {
    (0..MAP_TILES)
        .filter(|&t| w.tiles.county[t] as usize == county && w.tiles.flags[t] & flags::PLOT != 0)
        .count()
}

/// Line ablation: `castle_plot_tiles` using `tiles[0]` as the corner whatever the length turns red at the corner assertion.
#[test]
fn inner_realm_county_8_has_no_castle_tile_and_its_three_plot_tiles_give_the_position() {
    let Some(pack) = fixture("pack/L2_maps.dat") else {
        l2_testkit::skip!("no $LORDS2_FIXTURES/l2map/pack");
    };
    let set = MapSet::parse(&pack).unwrap();
    let w = world_of(&set.slot(28).unwrap());
    assert_eq!(w.castle_tile[8], 0);
    assert_eq!(w.castle[8], (48, 36));
    let map = l2_kingdom::CampaignMap::from_planes(&w.tiles.content, &w.tiles.flags, &w.tiles.bank, &w.tiles.county).unwrap();
    assert_eq!(
        l2_kingdom::map::castle_plot_tiles(&map, 8),
        [0, 1, l2_kingdom::map::MAP_DIM, l2_kingdom::map::MAP_DIM + 1],
        "Castle_StampTile at castleTile 0"
    );
    for c in (1..=w.county_count).filter(|&c| c != 8) {
        assert_ne!(w.castle_tile[c], 0, "county {c}");
    }
}

/// Line ablation: the `if n < plots.len()` guard again, on the fixture's five-plot county 7.
#[test]
fn patches_v2_counties_keep_their_odd_plot_counts() {
    let Some(bytes) = fixture("New_Patches (1).l2map") else {
        l2_testkit::skip!("no $LORDS2_FIXTURES/l2map");
    };
    let map = L2Map::parse(&bytes).unwrap();
    let w = world_of(&map.slot());
    let counts: Vec<(usize, usize)> =
        (1..=w.county_count).map(|c| (c, plots(&w, c))).filter(|&(_, n)| n != 4).collect();
    assert_eq!(counts, [(1, 3), (7, 5), (11, 3), (13, 3)]);
    for (c, n) in counts {
        let slots = w.dwelling_plots[c].iter().filter(|&&t| t != 0).count();
        assert_eq!(slots, n.min(4), "county {c}: {n} plots");
        assert_ne!(w.castle_tile[c], 0, "county {c}: its castle plot is whole");
    }
}
