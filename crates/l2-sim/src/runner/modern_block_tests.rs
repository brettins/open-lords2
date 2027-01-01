//! C437: units moved together under Modern controls form one block. `[I]` ours. Each test names the line whose removal
//! turns it red.

use super::modern_tests::*;
use super::*;

pub(super) fn units_of(r: &BattleRunner, realm: u8) -> Vec<usize> {
    (1..=MAX_UNITS).filter(|&u| r.units.get(u).is_live() && r.units.get(u).owner == realm).collect()
}

pub(super) fn where_sent(r: &BattleRunner, units: &[usize]) -> Vec<(u8, u8)> {
    let mut at: Vec<_> = units.iter().flat_map(|&u| r.members(u)).map(|m| r.fighters[m].target).collect();
    at.sort_unstable();
    at
}

pub(super) fn stand(r: &BattleRunner, units: &[usize]) -> Vec<(u8, u8)> {
    let mut at: Vec<_> = units.iter().flat_map(|&u| r.members(u)).map(|m| (r.fighters[m].x, r.fighters[m].y)).collect();
    at.sort_unstable();
    at
}

pub(super) fn rect(x: std::ops::Range<u8>, y: std::ops::Range<u8>) -> Vec<(u8, u8)> {
    x.flat_map(|x| y.clone().map(move |y| (x, y))).collect()
}

pub(super) fn send(r: &mut BattleRunner, units: &[usize], at: (u8, u8)) {
    r.command(ME, &men(r, units), Verb::Move, at, None, false);
    r.run(crate::unit::REFORM_ON_ORDER as u32 + 1);
}

fn block(r: &mut BattleRunner, cells: impl Fn(usize, usize) -> bool) {
    for c in (0..DIM * DIM).filter(|c| cells(c % DIM, c / DIM)) {
        r.field.cells[c].flags |= 0x10;
        r.sync_cell(c);
    }
}

/// Ablate `self.reform_block(unit)` in `reform_unit`: three rectangles on one cell. Ablate `paired` in
/// `friendly_step` and the second, short move takes over twice as long.
#[test]
fn three_units_far_apart_stand_in_one_block_and_again_after_a_second_move() {
    let mut r = duel(&[(Troop::Archers, 36)], &[(Troop::Peasants, 1)]);
    let mine = units_of(&r, ME);
    assert_eq!(mine.len(), 3);
    for (k, &u) in mine.iter().enumerate() {
        put(&mut r, u, 38, 50 + 7 * k as u8);
    }
    send(&mut r, &mine, (40, 40));
    r.run(1000);
    assert_eq!(stand(&r, &mine), rect(36..45, 39..43));
    send(&mut r, &mine, (43, 41));
    r.run(180);
    assert_eq!(stand(&r, &mine), rect(39..48, 40..44));
}

/// Ablate `trade_places` in `friendly_step`: a mixed block keeps holes.
#[test]
fn a_mixed_selection_fills_its_block() {
    let mix = [(Troop::Archers, 20), (Troop::Swordsmen, 16), (Troop::Knights, 10), (Troop::Pikemen, 14)];
    let mut r = duel(&mix, &[(Troop::Peasants, 1)]);
    let mine = units_of(&r, ME);
    send(&mut r, &mine, (40, 40));
    r.run(1700);
    let at = stand(&r, &mine);
    assert!(rect(35..46, 38..43).iter().all(|c| at.contains(c)), "{at:?}");
    assert!(at.iter().all(|c| (35..46).contains(&c.0) && (38..44).contains(&c.1)), "{at:?}");
}

/// Ablate `can_trade` in `request_path_with`: the place above the rock can only be reached past men who stand in theirs.
#[test]
fn a_man_reaches_a_place_shut_in_by_his_comrades() {
    let mix = [(Troop::Archers, 20), (Troop::Swordsmen, 16), (Troop::Knights, 10), (Troop::Pikemen, 13)];
    let mut r = duel(&mix, &[(Troop::Peasants, 1)]);
    let mine = units_of(&r, ME);
    block(&mut r, |x, y| (38..42).contains(&y) && x > 20 || (x, y) == (40, 44));
    send(&mut r, &mine, (40, 43));
    r.run(1000);
    let at = stand(&r, &mine);
    assert!(rect(35..46, 42..47).iter().all(|c| *c == (40, 44) || at.contains(c)), "{at:?}");
}

/// Ablate `!cell.path_blocked()` in `walkable_within`: places over the river, or in it.
#[test]
fn a_block_at_a_river_stays_on_the_bank_it_was_sent_to() {
    let mut r = duel(&[(Troop::Archers, 36)], &[(Troop::Peasants, 1)]);
    let mine = units_of(&r, ME);
    block(&mut r, |_, y| y == 40);
    send(&mut r, &mine, (40, 41));
    let mut at = where_sent(&r, &mine);
    assert!(at.iter().all(|c| (41..46).contains(&c.1)), "{at:?}");
    at.dedup();
    assert_eq!(at.len(), 36, "one place each");
}

/// Ablate the `taken` test in `block_slots`: two men sent to one cell.
#[test]
fn a_block_leaves_other_units_their_places() {
    let mut r = duel(&[(Troop::Archers, 24), (Troop::Pikemen, 8)], &[(Troop::Peasants, 1)]);
    let still = unit_of_troop(&r, Troop::Pikemen);
    put(&mut r, still, 40, 40);
    let mine: Vec<usize> = units_of(&r, ME).into_iter().filter(|&u| u != still).collect();
    assert!(mine.len() > 1);
    send(&mut r, &mine, (40, 40));
    let theirs = stand(&r, &[still]);
    assert!(where_sent(&r, &mine).iter().all(|c| !theirs.contains(c)));
}

/// Ablate the `kept` arm of `reform_block` and the men who have arrived are sent about again.
#[test]
fn the_500_frame_reform_leaves_men_in_their_places() {
    let mut r = duel(&[(Troop::Archers, 24)], &[(Troop::Peasants, 1)]);
    let mine = units_of(&r, ME);
    send(&mut r, &mine, (40, 40));
    r.run(900);
    let targets = |r: &BattleRunner| r.fighters.iter().map(|f| f.target).collect::<Vec<_>>();
    let before = targets(&r);
    let a = r.members(mine[0])[0];
    r.reform_unit(mine[0]);
    assert_eq!(targets(&r), before);
    let place = std::mem::replace(&mut r.fighters[a].target, (10, 70));
    super::movement::place(&mut r, a, 10, 70);
    r.reform_unit(mine[1]);
    assert_eq!(r.fighters[a].target, (10, 70), "not his unit's reform");
    r.reform_unit(mine[0]);
    assert_eq!(targets(&r), before);
    assert_eq!(r.block_slot_of(a), Some((place.0 as i32, place.1 as i32)));
}

/// The besieger's rule at the flag is not the garrison's. Ablate the `SIDE_B` test of `attacks_castle`: no block.
#[test]
fn a_garrison_sent_to_the_keep_forms_a_block_there() {
    let mut r = duel(&[(Troop::Peasants, 1)], &[(Troop::Swordsmen, 4), (Troop::Pikemen, 4)]);
    let (a, b) = (unit_of_troop(&r, Troop::Swordsmen), unit_of_troop(&r, Troop::Pikemen));
    put(&mut r, a, 20, 60);
    put(&mut r, b, 50, 60);
    r.siege.is_siege = true;
    r.field.cells[30 * DIM + 40].flags = crate::siege::FLAG_KEEP;
    r.command(FOE, &men(&r, &[a, b]), Verb::Move, (40, 30), None, false);
    assert!(r.block_units(a).is_some());
    r.siege.is_siege = false;
    r.run(crate::unit::REFORM_ON_ORDER as u32 + 1);
    assert_eq!(where_sent(&r, &[a, b]), rect(39..43, 30..32));
}

/// Ablate `self.is_modern(a)` in `block_mates`: Classic men trade places.
#[test]
fn classic_men_do_not_trade_places() {
    for modern in [false, true] {
        let mut r = duel(&[(Troop::Archers, 12)], &[(Troop::Peasants, 1)]);
        let unit = units_of(&r, ME)[0];
        put(&mut r, unit, 20, 40);
        if modern {
            announce(&mut r);
        }
        let (a, b) = (r.members(unit)[0], r.members(unit)[1]);
        r.fighters[a].target = (30, 40);
        assert_eq!(r.trade_places(a, b), modern);
        assert_eq!(r.fighters[b].target == (30, 40), modern);
    }
}

/// Ablate `!self.is_modern(unit)` in `block_units`: two Classic units sent to one cell share a rectangle.
#[test]
fn classic_units_keep_their_own_rectangles() {
    let mut r = duel(&[(Troop::Archers, 24)], &[(Troop::Peasants, 1)]);
    let mine = units_of(&r, ME);
    for &u in &mine {
        r.order_unit(u, 40, 40);
    }
    assert!(mine.len() > 1 && r.block_units(mine[0]).is_none());
    announce(&mut r);
    assert!(r.block_units(mine[0]).is_some());
}

/// Ablate `nearest_open`: each unit searches alone, and men of two units are sent to one cell.
#[test]
fn a_click_on_a_rock_forms_the_block_beside_it() {
    let mut r = duel(&[(Troop::Archers, 36)], &[(Troop::Peasants, 1)]);
    let mine = units_of(&r, ME);
    block(&mut r, |x, y| (37..44).contains(&x) && (37..44).contains(&y));
    send(&mut r, &mine, (40, 41));
    let mut at = where_sent(&r, &mine);
    assert!(at.iter().all(|c| c.1 > 42), "one side of it: {at:?}");
    at.dedup();
    assert_eq!(at.len(), 36);
}

/// `Formation_SlotIsUsable` (`0x0048A672`). Ablate `garrison` in `block_slots`: men are sent outside the walls.
#[test]
fn a_garrison_block_inside_the_walls_does_not_spill_onto_open_ground() {
    let mut r = duel(&[(Troop::Peasants, 1)], &[(Troop::Archers, 24)]);
    let theirs = units_of(&r, FOE);
    r.siege.is_siege = true;
    for c in 0..DIM * DIM {
        r.field.cells[c].surface = if c / DIM < 41 { crate::siege::SURFACE_BAILEY } else { 0 };
    }
    r.command(FOE, &men(&r, &theirs), Verb::Move, (40, 40), None, false);
    let slots = r.block_slots(&theirs, (40, 40), 24).expect("room inside");
    assert!(theirs.len() > 1 && slots.iter().all(|s| s.1 < 41), "{slots:?}");
}
