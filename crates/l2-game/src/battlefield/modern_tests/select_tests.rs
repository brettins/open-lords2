//! Issue 201: what a Modern seat's click, box, double click and Ctrl + click hold. The original picks
//! figures too (`BattleMen_SelectInBox` 0x00479B58) and splits on the release
//! (`BattleUnits_RegroupSelection` 0x00478987); Modern splits on the order. Each test names the line
//! whose removal turns it red.

use super::*;

/// Ablate `Some(f) => vec![f as u8]` in `m_release` (take his unit's men): more than one man is held.
/// Write `selected` anywhere: `figure.selected` is set, or the hash moves.
#[test]
fn a_click_picks_one_man_and_leaves_the_simulation_alone() {
    let mut b = seat();
    let a = units_of(&b, ME)[0];
    assert!(men_of(&b, a) > 1, "a unit of several figures");
    let before = (hash(&b), units_of(&b, ME));
    let p = man_px(&mut b, a);
    click(&mut b, p, false);
    assert_eq!(b.sel.len(), 1);
    assert_eq!(b.runner.unit_of(b.sel[0] as usize), a as usize);
    assert_eq!(b.banner_tiles().len(), 1);
    assert!(b.runner.sim.figures.iter().all(|f| f.selected == 0), "figure.selected untouched");
    assert_eq!((hash(&b), units_of(&b, ME)), before, "no regroup, no new unit, same digest");
    let free = (0..VIEW_ROWS * VIEW_COLS)
        .map(|i| ((b.cam.0 + i % VIEW_COLS) as u8, (b.cam.1 + i / VIEW_COLS) as u8))
        .find(|&(x, y)| b.runner.occupant_of(x, y).is_none())
        .expect("an empty cell in view");
    let p = cell_px(&b, free);
    click(&mut b, p, false);
    assert!(b.sel.is_empty(), "empty ground deselects");
}

/// Ablate `m_double_click`'s `my_men` (take the one man): the unit is not whole.
#[test]
fn a_double_click_takes_his_whole_unit_and_only_it() {
    let mut b = seat();
    let a = units_of(&b, ME)[0];
    hold(&mut b, a);
    assert_eq!(b.sel, men(&b, a));
    assert_eq!(b.banner_tiles().len(), 1, "one tile for the unit");
}

/// Ablate the `ctrl` arm in `m_release`: Ctrl + click holds one man.
#[test]
fn ctrl_click_takes_every_man_of_his_kind_in_view() {
    let mut b = seat();
    let a = units_of(&b, ME)[0];
    let p = man_px(&mut b, a);
    b.pointer = p;
    b.update_hover();
    b.m_press(p.0, p.1, false);
    b.m_release(p.0, p.1, false, true);
    let troop = b.runner.fighters[b.sel[0] as usize].troop;
    assert!(b.sel.len() > 1 && b.sel.iter().all(|&m| b.runner.fighters[m as usize].troop == troop));
}

/// Ablate `toggle` in `take`: a Shift click on a held man leaves him held. Ablate `add`: Shift replaces.
#[test]
fn shift_adds_a_man_and_a_second_shift_click_drops_him() {
    let mut b = seat();
    let (a, c) = (units_of(&b, ME)[0], units_of(&b, ME)[1]);
    let pa = man_px(&mut b, a);
    click(&mut b, pa, false);
    let first = b.sel[0];
    let pc = man_px(&mut b, c);
    click(&mut b, pc, true);
    assert_eq!(b.sel.len(), 2);
    let pa = man_px(&mut b, a);
    click(&mut b, pa, true);
    assert!(b.sel.len() == 1 && b.sel[0] != first, "a second Shift-click drops him");
}

/// Ablate the occupant test in `men_in`: the box holds men it does not cover. A box holds the men
/// standing in it and not the rest of their unit.
#[test]
fn a_box_takes_the_men_standing_in_it_and_not_their_unit() {
    let mut b = seat();
    let a = units_of(&b, ME)[0];
    let (x, y) = man_px(&mut b, a);
    b.pointer = (x - 15, y - 15);
    b.m_press(x - 15, y - 15, false);
    b.m_release(x + 14, y + 14, false, false);
    assert_eq!(b.sel.len(), 1, "a box round one man takes him");
    assert!(b.runner.sim.figures.iter().all(|f| f.selected == 0));
}

/// Ablate `units_of_men` in `BattleRunner::command` (order the whole unit): no unit is made and the
/// man's old unit walks. The split is the order's, never the click's.
#[test]
fn a_right_click_with_one_man_held_sends_him_alone_and_he_stays_held() {
    let mut b = seat();
    let a = units_of(&b, ME)[0];
    let p = man_px(&mut b, a);
    click(&mut b, p, false);
    let man = b.sel[0];
    let before = units_of(&b, ME).len();
    let stay = b.runner.units.get(a as usize).target_x;
    let dest = cell_px(&b, ((b.cam.0 + 9) as u8, (b.cam.1 + 5) as u8));
    b.pointer = dest;
    b.update_hover();
    assert!(b.m_right_click(dest.0, dest.1, false));
    assert_eq!(units_of(&b, ME).len(), before + 1, "he has a unit of his own");
    assert_eq!(b.runner.units.get(a as usize).target_x, stay, "the rest were not ordered");
    assert_eq!(b.sel, vec![man]);
}

/// Ablate `in_unit(m) != shift` in `m_click_banner`: a tile click keeps or drops the wrong men.
#[test]
fn a_tile_keeps_its_units_men_and_shift_drops_them() {
    let mut b = seat();
    b.select_all();
    let (all, tiles) = (b.sel.clone(), b.banner_tiles());
    assert_eq!(tiles.len(), units_of(&b, ME).len(), "a tile a unit");
    let r = BannerLayout::for_count(tiles.len()).rect(0);
    let first = men(&b, b.runner.unit_of(tiles[0].0) as u8);
    assert!(b.m_click_banner(r.x + 1, r.y + 1, true));
    assert_eq!(b.sel, all.iter().copied().filter(|m| !first.contains(m)).collect::<Vec<u8>>());
    b.select_all();
    assert!(b.m_click_banner(r.x + 1, r.y + 1, false));
    assert_eq!(b.sel, first);
}

/// Issue 205. Ablate `men < all` in `tile_part_of`: the whole unit reads as a part. Ablate `is_modern`
/// there: a Classic figure does.
#[test]
fn a_tile_says_when_it_holds_a_part_and_of_how_many_living_men() {
    let mut b = seat();
    let a = units_of(&b, ME)[0];
    let p = man_px(&mut b, a);
    click(&mut b, p, false);
    let tile = b.banner_tiles()[0];
    assert_eq!((tile.1, b.tile_part_of(tile)), (4, Some(32)), "a figure of 4, a unit of 8 figures");
    let dead = men(&b, a).into_iter().find(|m| !b.sel.contains(m)).expect("a man not held");
    b.runner.sim.figures[b.runner.fighters[dead as usize].sim].men = 0;
    assert_eq!(b.tile_part_of(tile), Some(28), "the fallen are not counted");
    hold(&mut b, a);
    assert_eq!(b.tile_part_of(b.banner_tiles()[0]), None, "a whole unit");
    b.controls = BattleControls::Classic;
    assert_eq!(b.tile_part_of(tile), None, "a Classic tile is one figure");
}

/// Ablate the `is_armed()` arm of `m_double_click`: armed, a quick second press on a man selects his
/// unit and orders nothing. A click while `A` is armed is an order, whichever click it is.
#[test]
fn armed_a_click_a_box_and_a_double_click_order_and_leave_the_selection() {
    for gesture in 0..3 {
        let mut b = seat();
        let (a, c) = (units_of(&b, ME)[0], units_of(&b, ME)[1]);
        let p = man_px(&mut b, a);
        click(&mut b, p, false);
        let held = b.sel.clone();
        assert!(b.m_key(Key::Char('A'), false) && b.is_armed());
        let (x, y) = man_px(&mut b, c);
        b.pointer = (x, y);
        b.update_hover();
        b.deferred = true;
        match gesture {
            0 => click(&mut b, (x, y), false),
            1 => {
                b.m_press(x, y, false);
                b.m_release(x + 40, y + 40, false, false);
            }
            _ => assert!(b.m_double_click(false)),
        }
        assert!(matches!(b.outbox.last(), Some(BattleOp::Command { verb: Verb::AttackMove, .. })), "gesture {gesture}");
        assert_eq!(b.sel, held, "gesture {gesture}");
        assert!(!b.is_armed());
    }
}
