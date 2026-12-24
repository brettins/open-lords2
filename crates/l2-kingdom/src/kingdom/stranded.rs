//! `[D]` #423: an army a save holds on a sea tile (#392) is set down on a free land tile near it (`Map_FindFreeTileNear` 0x0046733C, wider).

use super::Campaign;
use crate::map::{flags, MAP_DIM};
use crate::divide::free_tile_ring_within;
use crate::unit::UnitKind;

impl Campaign {
    /// Returns how many armies were moved; each loses its order, as a halted army does.
    pub fn land_stranded_armies(&mut self) -> usize {
        let stranded: Vec<usize> = self
            .units
            .iter()
            .filter(|(_, u)| u.kind == UnitKind::Army && self.map.flags_at(u.x, u.y) & flags::NO_COUNTY != 0)
            .map(|(id, _)| id)
            .collect();
        let mut moved = 0;
        for id in stranded {
            let Some((x, y)) = self.units.get(id).map(|u| u.tile()) else { continue };
            let Some((_, (nx, ny))) = free_tile_ring_within(&self.map, &self.units, x, y, MAP_DIM as i32) else { continue };
            let county = self.map.county_at(nx, ny);
            if let Some(u) = self.units.get_mut(id) {
                u.x = nx;
                u.y = ny;
                u.county = county;
                u.dest = None;
                u.path.clear();
                u.moving = false;
                u.ordered = false;
                u.sub_tile = 0;
            }
            moved += 1;
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit::Unit;

    fn sea_off_the_west_coast() -> Campaign {
        let mut c = Campaign::new();
        for y in 0..MAP_DIM as u8 {
            for x in 0..30u8 {
                c.map.set_flags(x, y, flags::NO_COUNTY);
            }
            for x in 30..MAP_DIM as u8 {
                c.map.set_county(x, y, 1);
            }
        }
        c
    }

    /// Ablation: delete the `dest`/`path` clearing and the path assertion fails; drop the `NO_COUNTY` filter and
    /// the on-land test army is moved.
    #[test]
    fn a_stranded_army_is_set_on_the_free_land_tile_near_it_with_its_order_cleared() {
        let mut c = sea_off_the_west_coast();
        let mut army = Unit::new(UnitKind::Army, 2, 27, 20);
        army.dest = Some((20, 20));
        army.path = vec![(26, 20), (25, 20)];
        army.moving = true;
        let id = c.units.spawn(army).unwrap();
        let mut blocker = Unit::new(UnitKind::Army, 3, 30, 20);
        blocker.county = 1;
        c.units.spawn(blocker).unwrap();
        assert_eq!(c.land_stranded_armies(), 1);
        let u = c.units.get(id).unwrap();
        assert_eq!((u.tile(), u.county, u.dest, u.path.len(), u.moving), ((30, 17), 1, None, 0, false));
    }

    #[test]
    fn an_army_on_land_and_a_ship_at_sea_stay_where_they_are() {
        let mut c = sea_off_the_west_coast();
        let on_land = c.units.spawn(Unit::new(UnitKind::Army, 2, 40, 40)).unwrap();
        let ship = c.units.spawn(Unit::new(UnitKind::Transport, 2, 10, 10)).unwrap();
        assert_eq!(c.land_stranded_armies(), 0);
        assert_eq!(c.units.get(on_land).unwrap().tile(), (40, 40));
        assert_eq!(c.units.get(ship).unwrap().tile(), (10, 10));
    }
}
