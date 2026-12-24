//! `[D]` #423: an army a save holds on a sea tile (#392) is set down on the nearest free land tile.

use super::Campaign;
use crate::map::{flags, MAP_DIM};
use crate::tables::{MOVE_COST_BLOCKED, MOVE_COST_IMPASSABLE};
use crate::unit::UnitKind;

impl Campaign {
    /// Returns how many armies were moved; each loses its order, as a halted army does.
    pub fn land_stranded_armies(&mut self) -> usize {
        let cost = self.map.cost_map();
        let landable = |c: &Campaign, x: u8, y: u8| {
            let step = cost.at(x, y);
            c.map.flags_at(x, y) & flags::NO_COUNTY == 0
                && step != MOVE_COST_IMPASSABLE as i16
                && step != MOVE_COST_BLOCKED as i16
                && c.units.at(x, y).is_none()
        };
        let stranded: Vec<usize> = self
            .units
            .iter()
            .filter(|(_, u)| u.kind == UnitKind::Army && self.map.flags_at(u.x, u.y) & flags::NO_COUNTY != 0)
            .map(|(id, _)| id)
            .collect();
        let mut moved = 0;
        for id in stranded {
            let Some(unit) = self.units.get(id) else { continue };
            let (x, y) = unit.tile();
            let found = (1..MAP_DIM as i32).find_map(|ring| {
                let mut best: Option<(i32, u8, u8)> = None;
                for dy in -ring..=ring {
                    for dx in -ring..=ring {
                        if dx.abs().max(dy.abs()) != ring {
                            continue;
                        }
                        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                        if !(0..MAP_DIM as i32).contains(&nx) || !(0..MAP_DIM as i32).contains(&ny) {
                            continue;
                        }
                        let (nx, ny) = (nx as u8, ny as u8);
                        let d2 = dx * dx + dy * dy;
                        if landable(self, nx, ny) && best.map_or(true, |(b, _, _)| d2 < b) {
                            best = Some((d2, nx, ny));
                        }
                    }
                }
                best
            });
            let Some((_, nx, ny)) = found else { continue };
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

    /// Ablation: delete the `dest`/`path` clearing and the path assertion fails; make `landable` ignore
    /// `NO_COUNTY` and the army stays at sea.
    #[test]
    fn a_stranded_army_is_set_on_the_nearest_free_land_tile_with_its_order_cleared() {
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
        assert_eq!((u.tile(), u.county, u.dest, u.path.len(), u.moving), ((30, 19), 1, None, 0, false));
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
