#![allow(unused_imports)]
use super::*;
use super::super::*;
use crate::figure::{State, SIDE_A, SIDE_B};
use crate::unit::CATEGORY_OF_TROOP;

fn walled(columns: &[(usize, u8)]) -> Fixture {
    let mut fx = Fixture::new(Troop::Swordsmen, Troop::Swordsmen, 2);
    fx.ai.is_siege = true;
    fx.ai.multiplayer = true;
    fx.field.surface = vec![0u8; CELLS];
    fx.field.elevation = vec![0u8; CELLS];
    for &(y, elevation) in columns {
        fx.field.surface[y * DIM + 30] = 4;
        fx.field.elevation[y * DIM + 30] = elevation;
    }
    fx
}

fn engine(fx: &mut Fixture, troop: Troop, men: &[(u8, State)]) -> usize {
    let u = fx.units.create(3, false, SIDE_B, CATEGORY_OF_TROOP[troop.index()]).unwrap();
    for &(y, state) in men {
        let mut f = Figure::new(troop, SIDE_B, 4);
        f.unit = u as u16;
        f.owner = 3;
        f.state = state;
        fx.figures.push(f);
        fx.positions.push((30, y));
    }
    u
}

fn settle(fx: &mut Fixture, u: usize) -> (Action, (i16, i16)) {
    for _ in 0..40 {
        fx.frames(200);
    }
    let unit = fx.units.get(u);
    (fx.ai.last_action[u], (unit.target_x, unit.target_y))
}

/// `Siege_FindCellSurface4(.., 0x14, 2)` (`00480000.c:5672`) skips a surface-4 cell above elevation 2.
/// Ablation: pass 4 for `max_elevation` in `siege_att_catapult`. (#377)
#[test]
fn the_catapult_passes_over_a_wall_cell_it_cannot_hurt() {
    let mut fx = walled(&[(50, 3), (40, 2)]);
    let u = engine(&mut fx, Troop::Catapults, &[(55, State::Idle)]);
    assert_eq!(settle(&mut fx, u), (Action::ToCell, (30, 40)), "the near cell is at elevation 3");
}

/// `Siege_FindCellSurface4(.., radius, 2)` (`00480000.c:5725`). Ablation: pass 4 in `siege_att_tower`. (#377)
#[test]
fn the_tower_passes_over_a_wall_cell_above_elevation_two() {
    let mut fx = walled(&[(43, 3), (41, 2)]);
    fx.ai.approach_score = 11;
    let u = engine(&mut fx, Troop::SiegeTowers, &[(55, State::Idle)]);
    assert_eq!(settle(&mut fx, u), (Action::ToCell, (30, 41)));
}

/// `UnitOrder_SiegeAttCatapult` (`:5670`) picks the first man with `owner != 0`, a dying one too.
/// Ablation: `is_alive()` for `owner == 0` in `siege_att_catapult`. (#383)
#[test]
fn the_catapult_starts_its_search_from_a_dying_man() {
    let mut fx = walled(&[(40, 2)]);
    let u = engine(&mut fx, Troop::Catapults, &[(55, State::Dead), (5, State::Idle)]);
    assert_eq!(settle(&mut fx, u), (Action::ToCell, (30, 40)), "the live man is 35 cells from any wall");
}

/// `UnitOrder_SiegeAttTower` (`:5717`) tests `owner != 0` too. Ablation: `is_alive()` in `siege_att_tower`. (#383)
#[test]
fn the_tower_starts_its_search_from_a_dying_man() {
    let mut fx = walled(&[(40, 2)]);
    fx.ai.approach_score = 11;
    let u = engine(&mut fx, Troop::SiegeTowers, &[(55, State::Dead), (2, State::Idle)]);
    assert_eq!(settle(&mut fx, u), (Action::ToCell, (30, 40)));
}

fn order_to_wall(fx: &mut Fixture, prefer: bool) -> (Action, (i16, i16)) {
    let mut world = World {
        units: &mut fx.units,
        figures: &mut fx.figures,
        positions: &fx.positions,
        field: &fx.field,
        ai: &mut fx.ai,
    };
    world.to_wall_near_target(fx.ai_unit, prefer);
    let unit = fx.units.get(fx.ai_unit);
    (fx.ai.last_action[fx.ai_unit], (unit.target_x, unit.target_y))
}

/// `Siege_FindCellSurface4(.., 0x14, 4)` (`00480000.c:5196-5206`, `:5238`) looks 20 cells round the enemy.
/// Ablation: radius 5 in `to_wall_near_target` is `DoNothing`. (#407)
#[test]
fn the_wall_is_found_eighteen_cells_from_the_enemy() {
    let mut fx = Fixture::new(Troop::Swordsmen, Troop::Swordsmen, 1);
    fx.field.surface = vec![0u8; CELLS];
    fx.field.elevation = vec![0u8; CELLS];
    fx.field.surface[12 * DIM + 40] = 4;
    assert_eq!(order_to_wall(&mut fx, true), (Action::ToWallNearPreferredTarget, (40, 12)));
}

/// `00480000.c:5190-5206` walks the unit's men in order and keeps the first whose target has a wall
/// in reach; the first man's nearer enemy has none. Ablation: score the enemies from the unit's
/// centre and search once, as before, and this is `DoNothing`. (#407)
#[test]
fn a_man_whose_enemy_has_no_wall_near_is_passed_over_for_the_next_man() {
    let mut fx = Fixture::new(Troop::Swordsmen, Troop::Swordsmen, 2);
    fx.positions = vec![(10, 50), (70, 50), (10, 45), (70, 40)];
    fx.field.surface = vec![0u8; CELLS];
    fx.field.elevation = vec![0u8; CELLS];
    fx.field.surface[25 * DIM + 70] = 4;
    assert_eq!(order_to_wall(&mut fx, false), (Action::ToWallNearAvoidedTarget, (70, 25)));
}

/// `Missile_FindTargetPreferShooters` (`0x00495956`): a shooter scores half, a siege engine +35 and is
/// skipped by a man with no missile weapon. Ablation: drop the halving, the skip or the +35 in `best_target`. (#407)
#[test]
fn the_preferring_search_halves_a_shooter_and_a_melee_man_cannot_see_an_engine() {
    let mut fx = Fixture::new(Troop::Swordsmen, Troop::Swordsmen, 2);
    fx.figures[3] = Figure::new(Troop::Archers, SIDE_A, 8);
    fx.figures[3].unit = fx.human_unit as u16;
    fx.figures[3].owner = 2;
    fx.positions = vec![(40, 50), (40, 50), (40, 40), (40, 35)];
    let mut world = World {
        units: &mut fx.units,
        figures: &mut fx.figures,
        positions: &fx.positions,
        field: &fx.field,
        ai: &mut fx.ai,
    };
    assert_eq!(world.weighted_target(0, true), Some(3), "15 halved beats 10");
    assert_eq!(world.weighted_target(0, false), Some(2), "15 doubled loses to 10");
    world.figures[2].troop = Troop::BatteringRams;
    world.positions = &[(40, 50), (40, 50), (40, 40), (40, 25)];
    assert_eq!(world.weighted_target(0, false), Some(3), "a ram at 10 is hidden from a swordsman; the archer is 50 doubled");
    world.figures[0].troop = Troop::Archers;
    assert_eq!(world.weighted_target(0, false), Some(2), "an archer sees it: 10 + 35 beats 50");
    world.figures[3].troop = Troop::Swordsmen;
    world.positions = &[(40, 50), (40, 50), (40, 40), (40, 30)];
    assert_eq!(world.weighted_target(0, false), Some(3), "10 + 35 loses to 20");
}
