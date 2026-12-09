#![allow(unused_imports)]
use super::*;
use super::selection_and_orders::*;
use super::siege_and_garrison::*;
use super::merging::*;
use super::movement_and_turn::*;
use super::*;
use super::battle_part::*;
use super::raising::*;
use super::division::*;
use l2_game::game::Assets;
use l2_game::input::{Event, Key};
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::battlefield as bf;
use l2_game::screens::{armoury, army, battle, divide, info, map};
use l2_game::Game;
use l2_kingdom::map::{flags, CampaignMap, MAP_DIM, MAP_TILES};
use l2_kingdom::unit::{TroopType, Unit, UnitKind};
use l2_kingdom::MercenaryBands;
use l2_view::campaign;


#[test]
fn the_two_screens_have_graduated_out_of_the_shell_table() {
    use l2_game::screens::shells;
    assert!(shells::find(0x17).is_none(), "the raise-army screen is implemented");
    assert!(shells::find(0x11).is_none(), "the army-division screen is implemented");
    assert!(
        !shells::SHELLS.iter().any(|s| s.name.to_lowercase().contains("mercenaries")),
        "and nothing in the table still claims there is a mercenaries screen",
    );
}

/// `FUN_00405487` (`0x00405487`) walks the screen lattice and calls
/// `Map_DrawArmies` (`0x00408438`) once per *cell*; the painter's whole body is
/// a walk of that one tile's unit list. So the pass is ordered by lattice row
/// then column, and a figure on a lower row covers one behind it. Ours iterated
/// `g_units` instead, so the lower id won — see
/// [`map::units_in_paint_order`](l2_game::screens::map::units_in_paint_order).
///
/// **Ablation.** Drop the `sort_unstable` in `units_in_paint_order` and the
/// first assertion goes red: the fixture's slots are deliberately the reverse
/// of its rows.
#[test]
fn armies_are_painted_down_the_lattice_and_not_up_the_unit_array() {
    let (mut g, _a) = world();
    let front = army_at(&mut g, 1, 1, 100, (6, 6)); // row 13
    let middle = army_at(&mut g, 1, 1, 100, (5, 5)); // row 11
    let sharing = army_at(&mut g, 1, 1, 100, (5, 5)); // row 11, the same tile
    let back = army_at(&mut g, 1, 1, 100, (4, 4)); // row 9
    assert!(front < middle && middle < sharing && sharing < back, "slots descend with depth");

    let order = map::units_in_paint_order(&g);
    assert_eq!(
        order,
        vec![back, middle, sharing, front],
        "the pass is lattice row, then column, then the tile's own list"
    );

    g.kingdom.campaign.units.get_mut(back).expect("the army").y = 9; // row 14
    assert_eq!(
        map::units_in_paint_order(&g).last().copied(),
        Some(back),
        "an army that marched to the front row is painted last"
    );
}



/// B298: `Map_DrawFrame` 0x004050F6 00400000.c:2830-2831 draws every herd before every unit,
/// so a merchant stands on the cows in front of it. Fixed, a row's herd is under its ball,
/// which is under its unit.
///
/// **Ablation.** Key the herds after the units (`(row, 3, col)` in `row_order`) and the
/// herd on the army's own tile is drawn over it; drop the row from the key and the herd in
/// front is drawn under it.
#[test]
fn a_herd_in_front_of_an_army_is_drawn_over_it_when_b298_is_fixed() {
    let (mut g, _a) = world();
    assert!(!g.presentation_quirks.units_in_depth_order, "the original's order by default");
    let army = army_at(&mut g, 1, 1, 100, (5, 5)); // row 11
    let behind = l2_kingdom::map::index(4, 4); // row 9
    let own = l2_kingdom::map::index(5, 5);
    let in_front = l2_kingdom::map::index(6, 6); // row 13
    let herds = [in_front, own, behind].map(|t| (t, map::Overlay::Herd));
    let order = map::row_order(&g, &herds, &[(5, 5)]);
    assert_eq!(
        order,
        vec![
            map::RowDraw::Herd(behind),
            map::RowDraw::Herd(own),
            map::RowDraw::Step(0),
            map::RowDraw::Unit(army),
            map::RowDraw::Herd(in_front),
        ],
    );
}

/// B298: a unit part-way across a step is drawn near the tile it left (`campaign::walk_offset`),
/// so it sorts with that tile when it is the deeper of the two.
///
/// **Ablation.** Drop the `sub_tile != 0` block in `row_order` and the herd on the tile the
/// army is leaving is drawn over it.
#[test]
fn a_unit_walking_up_screen_sorts_with_the_tile_it_is_leaving() {
    let (mut g, _a) = world();
    let army = army_at(&mut g, 1, 1, 100, (5, 5)); // row 11
    let left = l2_kingdom::map::index(6, 6); // row 13
    let u = g.kingdom.campaign.units.get_mut(army).expect("the army");
    let from = l2_kingdom::movement::STEP_DIRECTIONS.iter().position(|&d| d == (-1, -1));
    u.facing = from.expect("a diagonal step") as u8;
    u.sub_tile = 1;
    assert_eq!(
        map::row_order(&g, &[(left, map::Overlay::Herd)], &[]),
        vec![map::RowDraw::Herd(left), map::RowDraw::Unit(army)],
    );
}

/// B298: a garrison's banner is one of `Sprite_TopIt`'s overlays (`FUN_00405602`), so with the
/// switch on a banner in front of a unit is drawn after it, and one behind before it.
///
/// **Ablation.** Push the flags with layer 3 in `row_order` and the flag on the army's own tile
/// is drawn over it.
#[test]
fn a_flag_in_front_of_an_army_is_drawn_over_it_when_b298_is_fixed() {
    let (mut g, _a) = world();
    let army = army_at(&mut g, 1, 1, 100, (5, 5)); // row 11
    let own = l2_kingdom::map::index(5, 5);
    let in_front = l2_kingdom::map::index(6, 6); // row 13
    let flags = [(in_front, map::Overlay::Flag(0)), (own, map::Overlay::Flag(1))];
    assert_eq!(
        map::row_order(&g, &flags, &[]),
        vec![map::RowDraw::Flag(1), map::RowDraw::Unit(army), map::RowDraw::Flag(0)],
    );
}
