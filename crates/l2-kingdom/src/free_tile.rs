//! The free-tile box search, one copy for every caller (#147): a new army, a revolt, a transport,
//! a merchant and its next stop, a split army.

use crate::map::{flags, CampaignMap, MAP_DIM};
use crate::unit::Units;

/// `County_FindFreeRoadTile` (`0x00428007`) and `County_FindFreeOpenTile` (`0x00428078`) try
/// r = 1, 2, 3 around the anchor, `County +0x6C`/`+0x6D`. `[V]`
pub const COUNTY_RADIUS: i32 = 3;

/// `Map_FindFreeRoadTileNear` (`0x0046CFBD`): no unit and plane-0 bit `0x01`. `[V]`
pub fn road_near(map: &CampaignMap, units: &Units, at: (u8, u8), r: i32) -> Option<(u8, u8)> {
    scan_box(map, units, at, r, |f| f & flags::ROAD != 0)
}

/// `Map_FindFreeOpenTileNear` (`0x0046D130`): no unit and `(flags & 0xFD) == 0`, so a castle
/// plot is not free. `[V]`
pub fn open_near(map: &CampaignMap, units: &Units, at: (u8, u8), r: i32) -> Option<(u8, u8)> {
    scan_box(map, units, at, r, |f| f & !flags::BOUNDARY == 0)
}

/// `County_FindFreeRoadTile` (`0x00428007`).
pub fn county_road(map: &CampaignMap, units: &Units, anchor: (u8, u8)) -> Option<(u8, u8)> {
    (1..=COUNTY_RADIUS).find_map(|r| road_near(map, units, anchor, r))
}

/// `County_FindFreeOpenTile` (`0x00428078`).
pub fn county_open(map: &CampaignMap, units: &Units, anchor: (u8, u8)) -> Option<(u8, u8)> {
    (1..=COUNTY_RADIUS).find_map(|r| open_near(map, units, anchor, r))
}

/// Road, else open ground: `Army_Create` (`004a0000.c:4097`), `County_RaiseRevolt` (`:5010`),
/// `Transport_Spawn` (`00420000.c:3466`) and `Merchant_SpawnAll` (`:2829`). `[V]`
/// Neither search reads the county id (C47).
pub fn county_tile(map: &CampaignMap, units: &Units, anchor: (u8, u8)) -> Option<(u8, u8)> {
    county_road(map, units, anchor).or_else(|| county_open(map, units, anchor))
}

/// The `(2r+1)²` box from `(x-r, y-r)`, clipped to the map, y outside x
/// (`00460000.c:7889`-`7901`). `[V]`
fn scan_box(
    map: &CampaignMap,
    units: &Units,
    (ax, ay): (u8, u8),
    r: i32,
    accept: impl Fn(u8) -> bool,
) -> Option<(u8, u8)> {
    let span = |c: u8| (c as i32 - r).max(0)..(c as i32 + r + 1).min(MAP_DIM as i32);
    span(ay)
        .flat_map(|y| span(ax).map(move |x| (x as u8, y as u8)))
        .find(|&(x, y)| units.at(x, y).is_none() && accept(map.flags_at(x, y)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit::{Unit, UnitKind};

    /// Ablation: `scan_box` walking x outside y.
    #[test]
    fn a_box_is_searched_a_row_at_a_time() {
        let (mut map, units) = (CampaignMap::empty(), Units::new());
        map.set_flags(22, 18, flags::ROAD);
        map.set_flags(18, 19, flags::ROAD);
        assert_eq!(road_near(&map, &units, (20, 20), 2), Some((22, 18)));
        assert_eq!(county_tile(&map, &units, (20, 20)), Some((22, 18)));
    }

    /// Ablation: `span` without its `max` or its `min`.
    #[test]
    fn the_box_is_clipped_to_the_map() {
        let last = MAP_DIM as u8 - 1;
        let (map, units) = (CampaignMap::empty(), Units::new());
        assert_eq!(open_near(&map, &units, (0, 0), 3), Some((0, 0)));
        let mut full = CampaignMap::empty();
        full.flags.fill(flags::ROUGH);
        assert_eq!(open_near(&full, &units, (last, last), 3), None);
        full.set_flags(last, last, flags::BOUNDARY);
        assert_eq!(open_near(&full, &units, (last, last), 3), Some((last, last)));
    }

    /// Ablation: `county_tile` trying open ground first.
    #[test]
    fn a_road_three_tiles_off_beats_grass_beside_the_anchor() {
        let (mut map, mut units) = (CampaignMap::empty(), Units::new());
        map.set_flags(23, 20, flags::ROAD);
        assert_eq!(county_tile(&map, &units, (20, 20)), Some((23, 20)));
        units.put(1, Unit::new(UnitKind::Merchant, 6, 23, 20));
        assert_eq!(county_tile(&map, &units, (20, 20)), Some((19, 19)));
    }
}
