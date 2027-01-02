use super::*;
use l2_kingdom::map::terrain;
use l2_game::screens::confirm::Ask;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Target {
    OwnCastle,
    EnemyCastle,
    Village,
    Field,
    Army,
}

fn row_in_view() -> ((u8, u8), (u8, u8), (u8, u8)) {
    let seen = |x, y| pixel(x, y).is_some();
    let here = (0..64 * 61u32).map(|i| ((i % 61) as u8, (i / 61) as u8)).find(|&(x, y)| (0..3).all(|d| seen(x + d, y)));
    let (x, y) = here.expect("three squares in a row in view");
    ((x, y), (x + 1, y), (x + 2, y))
}

fn lay(g: &mut Game, row: [(u8, u8); 3], target: Target) {
    let map = &mut g.kingdom.campaign.map;
    for (x, y) in row {
        let t = y as usize * MAP_DIM + x as usize;
        (map.flags[t], map.terrain[t], map.county[t]) = (0, 0, 1);
    }
    g.kingdom.counties[1].owner = 1;
    g.kingdom.counties[1].castle_type = 2;
    g.kingdom.counties[2].owner = 2;
    let t = row[2].1 as usize * MAP_DIM + row[2].0 as usize;
    let map = &mut g.kingdom.campaign.map;
    (map.flags[t], map.terrain[t], map.county[t]) = match target {
        Target::OwnCastle => (flags::SETTLEMENT, 0x16, 1),
        Target::EnemyCastle => (flags::SETTLEMENT, 0x16, 2),
        Target::Village => (flags::PLOT, terrain::DWELLING, 2),
        Target::Field => (flags::FARMLAND, 5, 2),
        Target::Army => (0, 0, 1),
    };
}

fn sent(target: Target, left: i32) -> (Game, Machine, usize) {
    let (mut g, a, mut m) = on_the_map();
    let (here, mid, there) = row_in_view();
    lay(&mut g, [here, mid, there], target);
    if target == Target::Army {
        army_at(&mut g, 1, 1, 30, there);
    }
    let id = army_at(&mut g, 1, 1, 30, here);
    let u = g.kingdom.campaign.units.get_mut(id).unwrap();
    u.moves_used = u.move_allowance - left;
    click(&mut m, &mut g, &a, pixel(here.0, here.1).unwrap());
    click(&mut m, &mut g, &a, pixel(there.0, there.1).unwrap());
    (g, m, id)
}

fn asked(target: Target, m: &Machine) -> bool {
    let Some(ScreenId::Confirm(ask)) = m.top_id() else { return false };
    match target {
        Target::OwnCastle => matches!(ask, Ask::Garrison { .. }),
        Target::EnemyCastle => matches!(ask, Ask::Siege { .. }),
        Target::Village => matches!(ask, Ask::Slaughter { .. }),
        Target::Field => matches!(ask, Ask::DestroyField { .. }),
        Target::Army => matches!(ask, Ask::Combine { .. }),
    }
}

const TARGETS: [Target; 5] =
    [Target::OwnCastle, Target::EnemyCastle, Target::Village, Target::Field, Target::Army];

/// B401: the square between costs 3, so 4 moves leave one for the last step, which `Unit_Step`
/// (`0x00465D28`) takes whatever it costs. Ablation: `< u.moves_left()` in `Kingdom::arrives` to `< u.moves_left() - 1`.
#[test]
fn an_army_that_gets_there_on_its_last_move_is_asked_first() {
    for target in TARGETS {
        for left in [4, 5, 15] {
            let (g, m, id) = sent(target, left);
            assert!(asked(target, &m), "{target:?} with {left} moves");
            assert!(g.kingdom.campaign.units.get(id).is_some_and(|u| !u.moving), "nothing ordered yet");
        }
    }
}

/// `004a0000.c:3778`: out of reach this season, no question, and the army walks as far as it can.
/// Ablation: `< u.moves_left()` in `Kingdom::arrives` to `<=`.
#[test]
fn an_army_that_stops_short_is_not_asked() {
    for target in TARGETS {
        for left in [1, 3] {
            let (g, m, id) = sent(target, left);
            assert_eq!(m.top_id(), Some(ScreenId::Campaign), "{target:?} with {left} moves");
            assert!(g.kingdom.campaign.units.get(id).is_some_and(|u| u.moving), "{target:?} marches");
        }
    }
}

/// B401: an army still walking is measured from where it is, as `Unit_OrderMove` (`0x004A98FE`) floods
/// again. Ablation: `u.tile()` in `Kingdom::arrives` to the square to its west.
#[test]
fn an_army_that_walked_on_while_selected_is_asked() {
    let (mut g, a, mut m) = on_the_map();
    let (here, mid, there) = row_in_view();
    lay(&mut g, [here, mid, there], Target::OwnCastle);
    let id = army_at(&mut g, 1, 1, 30, here);
    click(&mut m, &mut g, &a, pixel(here.0, here.1).unwrap());
    let u = g.kingdom.campaign.units.get_mut(id).unwrap();
    (u.x, u.moves_used) = (mid.0, u.move_allowance - 1);
    click(&mut m, &mut g, &a, pixel(there.0, there.1).unwrap());
    assert!(asked(Target::OwnCastle, &m));
}

/// MoveOrder_Confirm 0x004A983B `:4031`: the garrisoned county's town refuses on the last step too. B401.
/// Ablation: `h.town = county` in `hover`.
#[test]
fn a_garrisoned_countys_town_refuses_on_the_last_move() {
    let (mut g, a, mut m) = on_the_map();
    let (here, mid, there) = row_in_view();
    lay(&mut g, [here, mid, there], Target::EnemyCastle);
    let t = there.1 as usize * MAP_DIM + there.0 as usize;
    g.kingdom.campaign.map.flags[t] = flags::CASTLE;
    let keep = army_at(&mut g, 2, 2, 10, (0, 0));
    l2_kingdom::station::restore(&mut g.kingdom.counties, &mut g.kingdom.campaign.units, &[(keep, 2)]).unwrap();
    let id = army_at(&mut g, 1, 1, 30, here);
    let u = g.kingdom.campaign.units.get_mut(id).unwrap();
    u.moves_used = u.move_allowance - 4;
    click(&mut m, &mut g, &a, pixel(here.0, here.1).unwrap());
    click(&mut m, &mut g, &a, pixel(there.0, there.1).unwrap());
    tick(&mut m, &mut g, &a);
    assert_eq!(g.messages.open().map(|r| r.group), Some(0x11E));
    assert!(g.kingdom.campaign.units.get(id).is_some_and(|u| !u.moving));
}
