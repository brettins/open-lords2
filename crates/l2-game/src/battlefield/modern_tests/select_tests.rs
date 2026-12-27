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

/// Ablate `kind_in_view` in `m_double_click` (take his unit): the type's other unit is left out. Ablate
/// the `ctrl` arm in `m_release`: Ctrl + click holds one man. Ablate the view's bounds in
/// `kind_in_view`: the men off the screen are held too.
#[test]
fn a_double_click_and_a_ctrl_click_take_every_man_of_his_kind_in_view() {
    let mut b = seat();
    let us = units_of(&b, ME);
    let kind = |b: &LiveBattle, m: u8| b.runner.fighters[m as usize].troop;
    let a = *us.iter().find(|&&u| us.iter().any(|&v| v != u && kind(&b, men(&b, v)[0]) == kind(&b, men(&b, u)[0]))).expect("two of a type");
    let p = man_px(&mut b, a);
    let troop = kind(&b, men(&b, a)[0]);
    let mut want: Vec<u8> = us.iter().flat_map(|&u| men(&b, u)).filter(|&m| kind(&b, m) == troop).collect();
    want.sort();
    let in_view = |b: &LiveBattle, m: u8| {
        let f = &b.runner.fighters[m as usize];
        (0..VIEW_COLS).contains(&(f.x as i32 - b.cam.0)) && (0..VIEW_ROWS).contains(&(f.y as i32 - b.cam.1))
    };
    want.retain(|&m| in_view(&b, m));
    assert!(want.len() > men(&b, a).len(), "a second unit of the type is in view");
    click(&mut b, p, false);
    assert!(b.m_double_click(false));
    assert_eq!(b.sel, want);
    b.sel.clear();
    b.m_press(p.0, p.1, false);
    b.m_release(p.0, p.1, false, true);
    assert_eq!(b.sel, want);
    let away = want[want.len() - 1];
    let f = &mut b.runner.fighters[away as usize];
    f.x = if f.x > 40 { 0 } else { 79 };
    assert!(b.m_double_click(false));
    assert!(!b.sel.contains(&away), "a man off the screen stays out");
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

/// Ablate `!= shift` in `m_click_banner`: a click and a Shift click do the same. Ablate `sort_by_key`
/// in `banner_tiles`: the types come in the order they were picked; ablate
/// `unit_of(f)` in its key: a unit's men stand apart. Ablate its `ctrl` test: one man.
/// Ablate `last_group = None`: the group key after a click on an icon moves the camera.
#[test]
fn an_icon_is_one_man_and_ctrl_takes_his_kind() {
    let mut b = seat();
    b.select_all();
    b.sel.reverse();
    // The first man changes places with one of the next unit: unit order is no longer figure order.
    let us = units_of(&b, ME);
    let (x, y) = (men(&b, us[0])[0], men(&b, us[1])[0]);
    let sim = |b: &LiveBattle, m: u8| b.runner.fighters[m as usize].sim;
    let (x, y) = (sim(&b, x), sim(&b, y));
    (b.runner.sim.figures[x].unit, b.runner.sim.figures[y].unit) = (us[1] as u16, us[0] as u16);
    let (all, tiles) = (b.sel.clone(), b.banner_tiles());
    assert_eq!(tiles.len(), all.len(), "an icon a man");
    let troop = |b: &LiveBattle, f: usize| b.runner.fighters[f].troop.index();
    let kinds: Vec<usize> = tiles.iter().map(|t| troop(&b, t.0)).collect();
    assert!(kinds.windows(2).all(|w| w[0] <= w[1]) && kinds[0] != kinds[kinds.len() - 1], "{kinds:?}");
    let order: Vec<_> = tiles.iter().map(|t| (troop(&b, t.0), b.runner.unit_of(t.0), t.0)).collect();
    assert!(order.is_sorted(), "a type, then a unit in it: {order:?}");
    let (r, man) = (b.banner_layout(tiles.len()).rect(1), tiles[1].0 as u8);
    let mut press = |shift, ctrl| {
        b.sel = all.clone();
        b.last_group = Some(0);
        assert!(b.m_click_banner(r.x + 1, r.y + 1, shift, ctrl));
        assert_eq!(b.last_group, None);
        b.sel.clone()
    };
    let but = |out: &dyn Fn(u8) -> bool| all.iter().copied().filter(|&m| !out(m)).collect::<Vec<u8>>();
    let (one, dropped, kind, no_kind) = (press(false, false), press(true, false), press(false, true), press(true, true));
    let of_kind = |m: u8| troop(&b, m as usize) == kinds[1];
    assert_eq!((one, dropped), (vec![man], but(&|m| m == man)));
    assert_eq!((kind, no_kind), (but(&|m| !of_kind(m)), but(&of_kind)));
}

/// Issue 205. Ablate the last row of `ICONS`: 80 men have 63 icons. Set a `size` to 22 x 18, the
/// original's small plate: the proportion assert fails.
#[test]
fn every_man_a_battle_can_hold_has_an_icon_in_the_panel_in_the_large_ones_shape() {
    let (w, h) = BANNERS_FEW.size;
    for n in 1..=l2_sim::MAX_FIGURES {
        let layout = BannerLayout::for_modern(n);
        assert!(layout.slots >= n, "{n}");
        let (iw, ih) = layout.size;
        assert!((iw * h - ih * w).abs() <= h, "{n}: {iw} x {ih}");
        let rects: Vec<Rect> = (0..n).map(|s| layout.rect(s)).collect();
        assert!(rects.iter().all(|r| r.x >= 480 && r.x + r.w <= 640 && r.y >= 0xB8 && r.y + r.h <= 0x19C), "{n}");
        assert!(rects.iter().enumerate().all(|(i, r)| rects[..i].iter().all(|q| !q.contains(r.x, r.y))), "{n}");
    }
}

/// Ablate the `is_armed()` arm of `m_double_click`: armed, a quick second press on a man selects his
/// kind and orders nothing. A click while `A` is armed is an order, whichever click it is.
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
