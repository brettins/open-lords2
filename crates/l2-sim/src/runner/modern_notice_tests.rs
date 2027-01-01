//! C430: which enemies a Modern unit without missiles goes for. Each test names the line whose removal turns it red.

use super::combat::tests_wall::wall;
use super::modern_tests::*;
use super::*;

const SPOT: (u8, u8) = (40, 40);

/// Four of our swordsmen with their corner at (20, 40), and `n` peasants who stay with theirs at `foe`.
fn with_foes(n: u16, foe: (u8, u8)) -> (BattleRunner, usize, usize) {
    let mut r = duel(&[(Troop::Swordsmen, 4)], &[(Troop::Peasants, n)]);
    let (mine, his) = (unit_of_troop(&r, Troop::Swordsmen), unit_of_troop(&r, Troop::Peasants));
    put(&mut r, mine, 20, 40);
    put(&mut r, his, foe.0, foe.1);
    // Halted, or the 500-frame reform takes them back to where they were raised.
    r.units.get_mut(his).halted = true;
    (r, mine, his)
}

fn attack_move(r: &mut BattleRunner, unit: usize) {
    r.command(ME, &men(r, &[unit]), Verb::AttackMove, SPOT, None, false).expect("the order is taken");
}

/// Ablation: `nearest_enemy_unit(unit, radius, 3)` for `foe_near` in `engage`.
#[test]
fn an_attack_move_fights_one_man_on_its_way_and_goes_on() {
    for (n, y, fights) in [(1, 45, true), (2, 45, true), (3, 45, true), (1, 49, true), (1, 50, false)] {
        let (mut r, mine, his) = with_foes(n, (32, y));
        attack_move(&mut r, mine);
        r.run(4_000);
        assert_eq!(r.members(his).iter().any(|&m| r.is_alive(m)), !fights, "{n} men at y {y}");
        for m in r.members(mine) {
            let f = &r.fighters[m];
            assert!(f.x.abs_diff(SPOT.0) <= 4 && f.y.abs_diff(SPOT.1) <= 4, "{n} men at y {y}: at {:?}", (f.x, f.y));
        }
    }
}

/// Ablations: the unit's centre for `men` in `foe_near`; its distance test out.
#[test]
fn the_distance_is_from_the_nearest_man() {
    for (x, near) in [(32, true), (33, false)] {
        let (r, mine, _) = with_foes(1, (x, 40));
        assert_eq!(r.foe_near(mine, 9), near, "{} cells", x - 23);
    }
}

/// Ablations, `blocked`, then `wall`, then `levels_allow`, out of `foe_near`.
#[test]
fn a_man_who_cannot_be_walked_to_is_passed_by() {
    let bar = |change: fn(&mut BattleRunner, usize)| {
        let (mut r, mine, _) = with_foes(1, (22, 45));
        for x in 0..DIM {
            change(&mut r, 43 * DIM + x);
        }
        assert_eq!(r.units.get(mine).side, SIDE_B);
        r.foe_near(mine, 9)
    };
    assert!(bar(|_, _| ()));
    assert!(!bar(|r, c| wall(r, c % DIM, c / DIM)), "a wall");
    assert!(!bar(|r, c| r.blocked[c] = true), "water");
    assert!(!bar(|r, c| r.field.cells[c].elevation += 2), "a cliff");
    assert!(bar(|r, c| r.field.cells[c].elevation += 1), "a slope");
}

/// A burning gap in a line of water, `shuns_fire` (C442). Ablations in `foe_near`: `fires.contains(&to)`, then `!fires.contains(&from)`,
/// then `foes.contains`.
#[test]
fn a_man_behind_fire_is_passed_by() {
    let burning = |foe: (u8, u8), man: Option<(u8, u8)>, fires: &[i32]| {
        let (mut r, mine, _) = with_foes(1, foe);
        announce(&mut r);
        for x in (0..DIM).filter(|&x| x != 22) {
            r.blocked[43 * DIM + x] = true;
        }
        if let Some((x, y)) = man {
            for m in r.members(mine) {
                super::movement::place(&mut r, m, x, y);
            }
        }
        for &y in fires {
            crate::fire::ignite(&mut r.field, &mut r.missiles, 22, y, 0, r.ai.quirks);
        }
        r.foe_near(mine, 9)
    };
    assert!(burning((22, 45), None, &[]), "the gap, no fire");
    assert!(!burning((22, 45), None, &[43]), "the gap on fire");
    assert!(burning((22, 43), None, &[43]), "an enemy in the fire");
    assert!(burning((22, 45), Some((22, 42)), &[42, 43]), "already in the fire");
}

/// `Cell_TryEnter` (`0x00490A44`, `00490000.c:285`) reads the wall flag on an empty cell only. Ablation: `foes.contains` out of `foe_near`.
#[test]
fn a_besieger_notices_a_man_standing_on_the_wall() {
    let (mut r, mine, _) = with_foes(1, (22, 43));
    for x in 0..DIM {
        wall(&mut r, x, 43);
    }
    assert!(r.foe_near(mine, 9));
}

/// `BattleUnit_Create` (`0x00480662`) makes a garrison's first bow unit category 9 and the next two 10. Ablations: `category == 1` for
/// `is_bow_unit` in `engage`, then in `join_melee`; `is_modern` out of `is_bow_unit` (`BattleUnit_JoinMelee` `0x0048F079` passes over 1 alone).
#[test]
fn a_garrisons_first_bows_shoot_and_do_not_charge() {
    for category in [1, 9, 10] {
        let mut r = duel(&[(Troop::Archers, 4)], &[(Troop::Peasants, 1)]);
        let (mine, foe) = (unit_of_troop(&r, Troop::Archers), unit_of_troop(&r, Troop::Peasants));
        put(&mut r, mine, 20, 40);
        put(&mut r, foe, 22, 45);
        r.units.get_mut(mine).category = category;
        announce(&mut r);
        r.step();
        assert!(states(&r, mine).iter().all(|&s| s == State::Shooting), "category {category}: {:?}", states(&r, mine));
        r.join_melee(mine);
        assert!(states(&r, mine).iter().all(|&s| s == State::Shooting), "category {category}, touched");
        r.units.get_mut(mine).human = false;
        r.join_melee(mine);
        let want = if category == 1 { State::Shooting } else { State::Chasing };
        assert!(states(&r, mine).iter().all(|&s| s == want), "category {category}, a computer's: {:?}", states(&r, mine));
    }
}

/// `Cell_TryEnter` lets side 0 through its own walls. Ablation: `side == SIDE_B` as `true` in `foe_near`.
#[test]
fn a_garrison_notices_a_besieger_past_its_own_wall() {
    let (mut r, mine, _) = with_foes(1, (22, 45));
    for x in 0..DIM {
        wall(&mut r, x, 43);
    }
    r.units.get_mut(mine).side = SIDE_A;
    for f in &mut r.fighters {
        f.side = if f.troop == Troop::Peasants { SIDE_B } else { SIDE_A };
    }
    assert!(r.foe_near(mine, 9));
}

/// The walk goes round the end of a bar: from (23, 40) to its first open column and back to x 22. Ablations: `2 *` as `1 *`, then
/// as `3 *`, in `foe_near`.
#[test]
fn a_man_is_noticed_at_a_walk_of_twice_the_distance_and_no_more() {
    for (open, near) in [(31, true), (32, false)] {
        let (mut r, mine, _) = with_foes(1, (22, 45));
        for x in 0..open {
            r.blocked[43 * DIM + x] = true;
        }
        // `Path_Search` (`0x0047095E`): the walker's own cell may be blocked. Ablation: `blocked[from]` for `blocked[to]`.
        for m in r.members(mine) {
            let f = &r.fighters[m];
            r.blocked[f.y as usize * DIM + f.x as usize] = true;
        }
        assert_eq!(r.foe_near(mine, 9), near, "open from {open}: {} steps", open - 23 + open - 22);
    }
}

/// Archers across a line of water hit them on their way. Ablation: `attacker_in_reach` out of `engage`.
#[test]
fn men_hit_by_archers_they_cannot_walk_to_go_on() {
    for (water, charge) in [(false, true), (true, false)] {
        let (mut r, mine, his) = with_foes(1, (26, 52));
        for x in 0..DIM {
            r.blocked[46 * DIM + x] = water;
        }
        attack_move(&mut r, mine);
        r.run(30);
        let u = r.units.get_mut(mine);
        (u.hit_memory, u.last_attacker) = (100, his as u16);
        r.step();
        assert_eq!(states(&r, mine).contains(&State::Chasing), charge, "water {water}");
    }
}
