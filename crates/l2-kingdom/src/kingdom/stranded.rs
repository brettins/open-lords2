//! `[D]` #423: an army a save holds on a sea tile is set down on a free land tile near it (`Map_FindFreeTileNear` 0x0046733C, wider).
//! The original can reach that state too: `Unit_TryEnterTile` 0x00466C3C (00460000.c:4697) does not test 0x04, only the stale cost map keeps armies off the sea (B108).

use super::Kingdom;
use crate::divide::free_tile_ring_within;
use crate::map::{flags, MAP_DIM};
use crate::unit::UnitKind;

impl Kingdom {
    /// Returns how many armies were moved; each is halted at its new tile, awaiting an order.
    pub fn land_stranded_armies(&mut self) -> usize {
        let campaign = &mut self.campaign;
        let stranded: Vec<usize> = campaign
            .units
            .iter()
            .filter(|(_, u)| u.kind == UnitKind::Army && campaign.map.flags_at(u.x, u.y) & flags::NO_COUNTY != 0)
            .map(|(id, _)| id)
            .collect();
        let mut moved = 0;
        for id in stranded {
            let Some((x, y)) = campaign.units.get(id).map(|u| u.tile()) else { continue };
            let Some((_, (nx, ny))) = free_tile_ring_within(&campaign.map, &campaign.units, x, y, MAP_DIM as i32) else {
                continue;
            };
            let county = campaign.map.county_at(nx, ny);
            if let Some(u) = campaign.units.get_mut(id) {
                u.x = nx;
                u.y = ny;
                u.county = county;
                u.dest = None;
                u.path.clear();
                u.moving = false;
                u.ordered = false;
                u.sub_tile = 0;
                u.needs_destination = true;
            }
            // Unit_LinkToTile 0x0046EDDF then Army_RecountCountyTroops, as FUN_00437535 (00430000.c:4164) places a unit [V].
            crate::movement::link_to_tile(&mut campaign.units, id);
            moved += 1;
        }
        if moved > 0 {
            campaign.units.recount_county_troops(&mut self.counties, &self.realms);
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit::Unit;

    fn sea_off_the_west_coast() -> Kingdom {
        let mut k = Kingdom::new(1);
        for y in 0..MAP_DIM as u8 {
            for x in 0..30u8 {
                k.campaign.map.set_flags(x, y, flags::NO_COUNTY);
            }
            for x in 30..MAP_DIM as u8 {
                k.campaign.map.set_county(x, y, 1);
            }
        }
        k
    }

    /// Ablation: delete `u.dest = None`, `u.path.clear()`, `u.moving = false`, `u.ordered = false`,
    /// `u.sub_tile = 0`, `u.needs_destination = true` or the recount, and the matching assertion fails.
    #[test]
    fn a_stranded_army_is_set_on_a_free_land_tile_near_it_and_halted_there() {
        let mut k = sea_off_the_west_coast();
        let mut army = Unit::new(UnitKind::Army, 2, 27, 20);
        army.men = 300;
        army.dest = Some((20, 20));
        army.path = vec![(26, 20), (25, 20)];
        army.moving = true;
        army.ordered = true;
        army.sub_tile = 5;
        army.needs_destination = false;
        let id = k.campaign.units.spawn(army).unwrap();
        let mut blocker = Unit::new(UnitKind::Army, 3, 30, 17);
        blocker.county = 1;
        k.campaign.units.spawn(blocker).unwrap();
        assert_eq!(k.land_stranded_armies(), 1);
        let u = k.campaign.units.get(id).unwrap();
        assert_eq!((u.tile(), u.county), ((30, 18), 1));
        assert_eq!((u.dest, u.path.len(), u.moving, u.ordered, u.sub_tile, u.needs_destination), (None, 0, false, false, 0, true));
        assert!(u.player_driven, "alone on its tile");
        assert_eq!(k.counties[1].friendly_troops + k.counties[1].enemy_troops, 300 + 0, "county 1's troop count was not recounted");
    }

    /// Ablation: drop the `NO_COUNTY` filter and the army on land is moved.
    #[test]
    fn an_army_on_land_stays_where_it_is() {
        let mut k = sea_off_the_west_coast();
        let on_land = k.campaign.units.spawn(Unit::new(UnitKind::Army, 2, 40, 40)).unwrap();
        assert_eq!(k.land_stranded_armies(), 0);
        assert_eq!(k.campaign.units.get(on_land).unwrap().tile(), (40, 40));
    }
}
