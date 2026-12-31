//! #530: a bow unit's `orderedTarget` (`+0x2C`), `BattleUnit_Order` `0x00479E90` and `BattleMan_FireMissile` `0x00483337`.

use super::*;

/// One archer at (40, 40), a near peasant five cells east and a far one nine south, all standing still.
fn archer_near_far(human: bool) -> (BattleRunner, usize, usize, usize) {
    let mut r = BattleRunner::deploy_armies(
        blank_field(),
        0x5EED,
        Army { troops: &[(Troop::Peasants, 2)], owner: 2, human },
        Army { troops: &[(Troop::Archers, 1)], owner: 1, human },
    );
    let s = r.fighters.iter().position(|f| f.troop == Troop::Archers).expect("the archer");
    let foes: Vec<usize> = (0..r.fighters.len()).filter(|&i| i != s).collect();
    for i in 0..r.fighters.len() {
        let (x, y) = match i {
            _ if i == s => (40, 40),
            _ if i == foes[0] => (45, 40),
            _ if i == foes[1] => (40, 49),
            _ => (2, 70),
        };
        movement::place(&mut r, i, x, y);
        r.fighters[i].target = (x, y);
        r.fighters[i].progress = Progress::default();
        r.sim.figures[r.fighters[i].sim].men = 5000;
    }
    r.settle();
    for u in 1..=MAX_UNITS {
        r.units.get_mut(u).halted = true;
    }
    (r, s, foes[0], foes[1])
}

/// The man each shot of `ticks` frames went at.
fn shots(r: &mut BattleRunner, s: usize, ticks: u32) -> Vec<usize> {
    let sim = r.fighters[s].sim;
    let mut at = Vec::new();
    for _ in 0..ticks {
        let before = r.sim.figures[sim].firing;
        r.step();
        if r.sim.figures[sim].firing > before {
            at.push(r.sim.figures[sim].target.expect("a shot has a target"));
        }
    }
    at
}

/// Ablations: the `ordered_target` write in `order_full`; `aim_at_ordered`'s call with the score of 0.
#[test]
fn archers_shoot_the_enemy_they_were_ordered_onto_and_then_the_nearest() {
    let (mut r, s, near, far) = archer_near_far(true);
    let (unit, near, far_sim) = (r.unit_of(s), r.fighters[near].sim, r.fighters[far].sim);
    assert!(shots(&mut r, s, 160).iter().all(|&t| t == near), "with no order, the nearest");
    r.order_full(unit, 40, 49, Some(far), false, Formation::Keep);
    let ordered = shots(&mut r, s, 400);
    assert!(ordered.len() > 5 && ordered.iter().all(|&t| t == far_sim), "{ordered:?}");

    r.order_unit(unit, 40, 40);
    assert_eq!(r.units.get(unit).ordered_target, Some(far_sim as u16), "a move order keeps him");

    r.sim.figures[far_sim].state = State::Dead;
    // `00480000.c:1446-1453`: he keeps the ordered man until the body is freed, 81 frames on [V]
    let body = shots(&mut r, s, 81);
    assert!(!body.is_empty() && body.iter().all(|&t| t == far_sim), "{body:?}");
    let after = shots(&mut r, s, 160);
    assert!(!after.is_empty() && after.iter().all(|&t| t == near), "{after:?}");
    assert_eq!(r.units.get(unit).ordered_target, None);
}

/// `00480000.c:1460`-`1463`. Ablation: the `None` written beside `NO_TARGET_RESET`.
#[test]
fn an_ordered_enemy_is_dropped_when_nobody_is_in_range() {
    let (mut r, s, near, far) = archer_near_far(true);
    let unit = r.unit_of(s);
    r.units.get_mut(unit).ordered_target = Some(r.fighters[far].sim as u16);
    for (i, y) in [(near, 70), (far, 75)] {
        movement::place(&mut r, i, 70, y);
        r.fighters[i].target = (70, y);
    }
    r.settle();
    assert!(shots(&mut r, s, 100).is_empty());
    assert_eq!(r.units.get(unit).ordered_target, None);
}

/// `00490000.c:2087`-`2093`: distance 0, and still 35 for an engine. Ablation: the 35 left off him.
#[test]
fn an_ordered_enemy_scores_nothing_but_the_engines_thirty_five() {
    let (mut r, s, near, far) = archer_near_far(true);
    let (unit, near, far) = (r.unit_of(s), r.fighters[near].sim, r.fighters[far].sim);
    r.units.get_mut(unit).ordered_target = Some(far as u16);
    assert_eq!(r.missile_target(s, 15), Some(far));
    r.sim.figures[far].troop = Troop::Catapults;
    assert_eq!(r.missile_target(s, 15), Some(near), "5 cells against 35");
}

/// `BattleUnit_Classify` before `category < 5`, `00470000.c:4373`. Ablation: the stored category for `classify`.
#[test]
fn a_garrisons_bows_keep_the_enemy_they_are_ordered_onto() {
    let (mut r, s, _, far) = archer_near_far(true);
    let unit = r.unit_of(s);
    r.units.get_mut(unit).category = 9;
    r.order_full(unit, 40, 49, Some(far), false, Formation::Keep);
    assert_eq!((r.units.get(unit).category, r.units.get(unit).ordered_target), (1, Some(r.fighters[far].sim as u16)));
}

/// `[I]` ours. Ablations: the two clears in `run_verb`.
#[test]
fn a_modern_move_lets_the_ordered_enemy_go() {
    let (mut r, s, _, far) = archer_near_far(true);
    let (unit, sim) = (r.unit_of(s), s as u8);
    r.command(1, &[sim], Verb::AttackMove, (40, 49), Some(far), false);
    assert_eq!(r.units.get(unit).ordered_target, Some(r.fighters[far].sim as u16));
    r.command(1, &[sim], Verb::Move, (42, 42), None, false);
    assert_eq!(r.units.get(unit).ordered_target, None);
    for verb in [Verb::Stop, Verb::Hold] {
        r.units.get_mut(unit).ordered_target = Some(1);
        r.command(1, &[sim], verb, (42, 42), None, false);
        assert_eq!(r.units.get(unit).ordered_target, None, "{verb:?}");
    }
}

/// `[I]` ours. Ablation: `near` for `ordered` in `engage`'s `shoot_at_unit`.
#[test]
fn a_modern_attack_goes_to_the_ordered_enemys_unit_and_not_the_nearer_one() {
    let (mut r, s, near, far) = archer_near_far(true);
    // The far man in a unit of his own.
    let (unit, foe) = (r.unit_of(s), r.unit_of(near));
    let own = r.units.create(2, true, r.units.get(foe).side, 3).expect("a free unit");
    r.units.get_mut(own).halted = true;
    r.sim.figures[r.fighters[far].sim].unit = own as u16;
    let BattleRunner { units, sim, .. } = &mut r;
    units.rebuild_from_figures(&mut sim.figures);
    r.units.get_mut(unit).halted = false;
    r.command(1, &[s as u8], Verb::AttackMove, (40, 49), Some(far), false);
    let went = shots(&mut r, s, 400);
    let far = r.fighters[far].sim;
    assert!(went.len() > 3 && went.iter().all(|&t| t == far), "{went:?}, the ordered man is {far}");

    // Ablation: the `aim_within` call.
    let man = r.fighters.iter().position(|f| f.sim == far).expect("him");
    let place = |r: &mut BattleRunner, y| {
        movement::place(r, man, 40, y);
        r.fighters[man].target = (40, y);
        r.settle();
    };
    place(&mut r, 70);
    let near = r.fighters[near].sim;
    let went = shots(&mut r, s, 400);
    assert!(went.len() > 3 && went.iter().all(|&t| t == near), "out of range: {went:?}");
    place(&mut r, 49);
    let went = shots(&mut r, s, 400);
    assert!(went.len() > 3 && went.iter().all(|&t| t == far), "back in range: {went:?}");
}

/// `00470000.c:4361`. Ablation: the `None` in `order_full`'s woodland arm.
#[test]
fn an_order_to_burn_a_wood_lets_the_ordered_enemy_go() {
    let (mut r, s, _, far) = archer_near_far(true);
    let unit = r.unit_of(s);
    let side = r.units.get(unit).side;
    r.units.get_mut(unit).ordered_target = Some(r.fighters[far].sim as u16);
    r.units.get_mut(unit).side = SIDE_A;
    r.units.get_mut(unit).category = 9; // ablation: the stored category in the woodland arm
    r.order_full(unit, 40, 52, None, true, Formation::Keep);
    assert_eq!(r.units.get(unit).ordered_target, None, "raised on side {side}");
}

/// A right click on an enemy is a `Move` with him in it. Ablation: the `ordered_target` write in `order_full`.
#[test]
fn a_modern_click_on_an_enemy_is_shot_at() {
    let (mut r, s, _, far) = archer_near_far(true);
    r.command(1, &[s as u8], Verb::Move, (40, 49), Some(far), false);
    let (went, far) = (shots(&mut r, s, 400), r.fighters[far].sim);
    assert!(went.len() > 3 && went.iter().all(|&t| t == far), "{went:?}, the ordered man is {far}");
}

/// `[I]` ours: `range - 2` is 13 for a bow and 6 for a crossbow. Ablation: `aim_within` with the first man's reach.
#[test]
fn a_crossbowman_among_archers_shoots_within_his_own_range() {
    let mut r = BattleRunner::deploy_armies(
        blank_field(),
        0x5EED,
        Army { troops: &[(Troop::Peasants, 2)], owner: 2, human: true },
        Army { troops: &[(Troop::Archers, 2)], owner: 1, human: true },
    );
    let of = |t| (0..r.fighters.len()).filter(|&i| r.fighters[i].troop == t).collect::<Vec<_>>();
    let (bows, foes) = (of(Troop::Archers), of(Troop::Peasants));
    for (i, x, y) in [(bows[0], 40, 40), (bows[1], 40, 41), (foes[0], 44, 40), (foes[1], 50, 41)] {
        movement::place(&mut r, i, x, y);
        r.fighters[i].target = (x, y);
        r.fighters[i].progress = Progress::default();
        r.sim.figures[r.fighters[i].sim].men = 5000;
    }
    let crossbow = r.fighters[bows[1]].sim;
    r.fighters[bows[1]].troop = Troop::Crossbowmen;
    r.sim.figures[crossbow].troop = Troop::Crossbowmen;
    r.settle();
    let (unit, foe) = (r.unit_of(bows[0]), r.unit_of(foes[0]));
    r.units.get_mut(foe).halted = true;
    r.command(1, &[bows[0] as u8, bows[1] as u8], Verb::Stop, (40, 40), None, false);
    r.units.get_mut(unit).ordered_target = Some(r.fighters[foes[1]].sim as u16);
    let (went, near) = (shots(&mut r, bows[1], 600), r.fighters[foes[0]].sim);
    assert!(went.len() > 2 && went.iter().all(|&t| t == near), "{went:?}, in his range is {near}");
}

/// `[D]` a damaged save's unit number. Ablations: `ordered_by`'s bound; the one beside `NO_TARGET_RESET`; `is_modern`'s.
#[test]
fn numbers_past_the_tables_are_not_followed() {
    let (mut r, s, near, far) = archer_near_far(true);
    for (i, y) in [(near, 70), (far, 75)] {
        movement::place(&mut r, i, 70, y);
        r.fighters[i].target = (70, y);
    }
    r.settle();
    let sim = r.fighters[s].sim;
    r.sim.figures[sim].unit = 200;
    assert!(shots(&mut r, s, 100).is_empty());
}
