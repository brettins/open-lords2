//! #561: a unit of bows and melee men ordered onto an enemy, `BattleUnit_Order`'s last arm (`00470000.c:4417`-`4450`).

use super::*;

/// Three archers and three swordsmen of owner 1 picked into one unit at (40, 40), and a peasant at (40, 58).
fn mixed() -> (BattleRunner, usize, usize) {
    let mut r = BattleRunner::deploy_armies(
        blank_field(),
        0x5EED,
        Army { troops: &[(Troop::Peasants, 1)], owner: 2, human: true },
        Army { troops: &[(Troop::Archers, 3), (Troop::Swordsmen, 3)], owner: 1, human: true },
    );
    let mut foe = 0;
    let mut n = 0;
    for i in 0..r.fighters.len() {
        let (x, y) = if r.fighters[i].troop == Troop::Peasants {
            foe = i;
            (40, 58)
        } else {
            n += 1;
            r.sim.figures[r.fighters[i].sim].selected = 1;
            (38 + n, 40)
        };
        movement::place(&mut r, i, x, y);
        r.fighters[i].target = (x, y);
        r.fighters[i].progress = Progress::default();
        r.sim.figures[r.fighters[i].sim].men = 5000;
    }
    r.settle();
    let unit = r.regroup_selection(1);
    r.settle();
    let foe_unit = r.unit_of(foe);
    r.units.get_mut(foe_unit).halted = true;
    (r, unit, foe)
}

fn of(r: &BattleRunner, troop: Troop) -> Vec<usize> {
    (0..r.fighters.len()).filter(|&i| r.fighters[i].troop == troop).collect()
}

/// Ablations: the call in `order_full`; `selected = 0`; the new unit's `side`.
#[test]
fn melee_men_go_to_the_enemy_and_the_archers_beside_them_stay() {
    let (mut r, unit, foe) = mixed();
    let (bows, swords) = (of(&r, Troop::Archers), of(&r, Troop::Swordsmen));
    let (side, before) = (r.units.get(unit).side, *r.units.get(unit));
    assert!(bows.iter().chain(&swords).all(|&m| r.unit_of(m) == unit), "one unit before the order");
    assert!(r.order_selected(1, 40, 58, Some(foe), false));

    let new = r.unit_of(swords[0]);
    assert!(new != unit && swords.iter().all(|&m| r.unit_of(m) == new) && bows.iter().all(|&m| r.unit_of(m) == unit));
    let (old, sent) = (*r.units.get(unit), *r.units.get(new));
    assert_eq!((sent.target_x, sent.target_y, sent.category, sent.side), (40, 58, 3, side), "the enemy's own cell");
    assert_eq!((old.target_x, old.target_y, old.ordered_target), (before.target_x, before.target_y, None));
    let picked = |m: &usize| r.sim.figures[r.fighters[*m].sim].selected == 1;
    assert!(swords.iter().all(picked) && !bows.iter().any(picked));

    for _ in 0..900 {
        r.step();
    }
    assert!(bows.iter().all(|&m| r.fighters[m].y < 44), "the archers stay");
    assert!(swords.iter().any(|&m| r.fighters[m].y > 55), "{:?}", swords.iter().map(|&m| (r.fighters[m].x, r.fighters[m].y)).collect::<Vec<_>>());
}

/// `:4430` tests `BattleUnit_Alloc`. Ablation: an order in the `else` of `create`.
#[test]
fn with_no_free_unit_nobody_is_sent() {
    let (mut r, unit, foe) = mixed();
    let side = r.units.get(unit).side;
    while r.units.create(2, true, side, 3).is_some() {}
    let to = (r.units.get(unit).target_x, r.units.get(unit).target_y);
    r.order_full(unit, 40, 58, Some(foe), false, Formation::Keep);
    assert_eq!((r.units.get(unit).target_x, r.units.get(unit).target_y), to);
    assert!(of(&r, Troop::Swordsmen).iter().all(|&m| r.unit_of(m) == unit));
}

/// A move with no enemy in it sends the unit whole, `:4352`. Ablation: the `target` test.
#[test]
fn a_mixed_unit_moves_as_one() {
    let (mut r, unit, _) = mixed();
    r.order_selected(1, 40, 55, None, false);
    assert!((0..r.fighters.len()).filter(|&m| r.unit_of(m) == unit).count() == 6);
}

/// `[I]` ours, C375. Ablation: the `plays` test.
#[test]
fn a_modern_unit_goes_to_the_enemy_whole() {
    let (mut r, unit, foe) = mixed();
    let men: Vec<u8> = (0..r.fighters.len()).filter(|&m| r.unit_of(m) == unit).map(|m| m as u8).collect();
    r.command(1, &men, Verb::Move, (40, 58), Some(foe), false);
    assert!(men.iter().all(|&m| r.unit_of(m as usize) == unit));
}

/// `:4324`, `:4328`, `:4337`. Ablations: each of the three lines; the men's `target`; the unit's `ordered_target` cleared.
#[test]
fn the_archers_left_behind_keep_all_but_their_fire_arrow_and_hold() {
    let (mut r, unit, foe) = mixed();
    let (bow, foe_sim) = (r.fighters[of(&r, Troop::Archers)[0]].sim, r.fighters[foe].sim);
    let u = r.units.get_mut(unit);
    (u.in_melee, u.target_cell, u.ordered_target) = (true, 5, Some(foe_sim as u16));
    r.sim.figures[bow].straffed = true;
    r.order_full(unit, 40, 58, Some(foe), false, Formation::Keep);
    let u = r.units.get(unit);
    assert!(u.order_lock > 0 && !r.sim.figures[bow].straffed);
    assert_eq!((u.target_cell, u.ordered_target), (0, Some(foe_sim as u16)), "the enemy they had");
    assert!(of(&r, Troop::Swordsmen).iter().all(|&m| r.sim.figures[r.fighters[m].sim].target == Some(foe_sim)));
}
