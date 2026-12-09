#![allow(unused_imports)]
use super::*;
use super::selection_and_orders::*;
use super::siege_and_garrison::*;
use super::movement_and_turn::*;
use super::rendering::*;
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

use l2_game::screens::battlefield::CONFIRM_YES;
use l2_game::screens::confirm::Ask;

/// `Map_ConfirmMoveOrder` (`0x004A9252`) asks `L2.eng` 10/5 at order time off `g_hoverMergeUnit`;
/// `MoveOrder_ConfirmCombine` (`0x004A975D`)'s yes hands it to `Unit_OrderMove` as `+0x152`, and
/// `Unit_EnterOccupiedTile` (`0x004658C1`) `Army_Combine`s the occupant into the mover on arrival.
/// CNEW-garrison-lifecycle. Its ablation: the merge rung in `garrison::pick`.
#[test]
fn ordering_an_army_onto_your_own_asks_to_combine_and_they_merge_on_arrival() {
    let (mut g, a, mut m) = on_the_map();
    let (here, there) = adjacent_pair(|x| x < 30);
    let mover = army_at(&mut g, 1, 1, 120, here);
    let standing = army_at(&mut g, 1, 1, 200, there);
    click(&mut m, &mut g, &a, pixel(here.0, here.1).unwrap());
    click(&mut m, &mut g, &a, pixel(there.0, there.1).unwrap());
    let asked = Ask::Combine { unit: mover, dest: there, into: standing };
    assert_eq!(m.top_id(), Some(ScreenId::Confirm(asked)));

    press_and_wait(&mut m, &mut g, &a, on(CONFIRM_YES));
    run_until(&mut m, &mut g, &a, "the merge", |_, g| g.kingdom.campaign.units.get(standing).is_none());
    assert_eq!(g.kingdom.campaign.units.get(mover).map(|u| u.men), Some(320));
}

/// `Unit_EnterOccupiedTile` (`0x004658C1`) :4267-4272: a human army walks over its own when `+0x152`
/// does not name it. CNEW-garrison-lifecycle closes C226. Its ablation: the `merge as usize != occ` test.
#[test]
fn marching_past_your_own_army_neither_stops_nor_asks() {
    let (mut g, a, mut m) = on_the_map();
    let (here, there) = adjacent_pair(|x| x < 29);
    let beyond = (there.0 + 1, there.1);
    let mover = army_at(&mut g, 1, 1, 120, here);
    let standing = army_at(&mut g, 1, 1, 200, there);
    click(&mut m, &mut g, &a, pixel(here.0, here.1).unwrap());
    click(&mut m, &mut g, &a, pixel(beyond.0, beyond.1).unwrap());
    assert_eq!(m.top_id(), Some(ScreenId::Campaign), "no question for an empty tile");
    run_until(&mut m, &mut g, &a, "the march", |_, g| {
        g.kingdom.campaign.units.get(mover).is_some_and(|u| u.tile() == beyond)
    });
    assert_eq!(m.top_id(), Some(ScreenId::Campaign));
    assert_eq!(g.kingdom.campaign.units.get(standing).map(|u| u.men), Some(200));
    assert_eq!(g.kingdom.campaign.units.get(mover).map(|u| u.men), Some(120));
}

/// `MoveOrder_ConfirmCombine` (`0x004A975D`): `men[into] + men[unit] < 0x5DD`, else
/// `Msg_Enqueue(0, g_localPlayer, 0x112, …)` and no order. Its ablation: the `< 0x5DD` test.
#[test]
fn a_combine_over_the_cap_is_refused_with_message_0x112() {
    let (mut g, a, mut m) = on_the_map();
    let (here, there) = adjacent_pair(|x| x < 30);
    let mover = army_at(&mut g, 1, 1, 1_000, here);
    army_at(&mut g, 1, 1, 600, there);
    click(&mut m, &mut g, &a, pixel(here.0, here.1).unwrap());
    click(&mut m, &mut g, &a, pixel(there.0, there.1).unwrap());
    press_and_wait(&mut m, &mut g, &a, on(CONFIRM_YES));
    tick(&mut m, &mut g, &a);
    assert!(g.kingdom.campaign.units.get(mover).is_some_and(|u| !u.moving));
    assert_eq!(g.messages.open().map(|r| r.group), Some(0x112));
}
