//! C272, the fix round: what a Modern order does and does not touch, against `BattleUnit_Order`
//! (0x00479E90) and the AI's own calls. Each test names the line whose removal turns it red.

use super::modern_tests::*;
use super::*;

/// Ablate `min_figures` (3 for a melee unit): a two-man foe is an enemy unit to the Modern unit.
/// `Enemy_NearestUnit(unit, 9, 3)`, 00480000.c:4498.
#[test]
fn a_modern_melee_unit_ignores_a_foe_of_two_men_and_charges_one_of_three() {
    for (men, charges) in [(2u16, false), (3, true)] {
        let mut r = duel(&[(Troop::Swordsmen, 4)], &[(Troop::Peasants, men)]);
        let (mine, foe) = (unit_of_troop(&r, Troop::Swordsmen), unit_of_troop(&r, Troop::Peasants));
        put(&mut r, mine, 20, 40);
        put(&mut r, foe, 27, 40);
        announce(&mut r);
        r.step();
        assert_eq!(r.units.get(mine).halted, charges, "{men} men");
    }
}

/// Ablate: put `self.reform_unit(unit)` back at the end of `run_verb` and the men have their slots
/// at once instead of when `reTarg` (0x14) runs out.
#[test]
fn an_order_reforms_the_unit_when_its_retarg_runs_out_not_at_once() {
    let mut r = duel(&[(Troop::Swordsmen, 4)], &[(Troop::Peasants, 1)]);
    let mine = unit_of_troop(&r, Troop::Swordsmen);
    put(&mut r, mine, 20, 40);
    r.command(ME, &men(&r, &[mine]), Verb::Move, (40, 40), None, false);
    let stood = |r: &BattleRunner| {
        r.members(mine).into_iter().all(|m| r.fighters[m].target == (r.fighters[m].x, r.fighters[m].y))
    };
    assert!(stood(&r), "BattleUnit_Order sets reTarg, it does not reform");
    r.run(5);
    assert!(stood(&r), "five frames in, reTarg has not run out");
    r.run(20);
    assert!(!stood(&r), "BattleUnit_Reform sent the men");
}

/// Ablate `woodland` in `run_verb` (a literal false, as it was): the bows get no fire arrow.
/// `Battle_OrderSelection` 00430000.c:7318 passes `DAT_0053E874`; `BattleUnit_Order` writes `+0x30`.
#[test]
fn a_missile_unit_ordered_onto_woodland_gets_its_fire_arrow_cell() {
    for (surface, armed) in [(15u8, true), (0, false)] {
        // The fire arrow is a side-0 unit's (`BattleUnit_Order`), the second army's.
        let mut r = BattleRunner::deploy_armies(
            blank_field(),
            DEFAULT_SEED,
            Army { troops: &[(Troop::Peasants, 1)], owner: FOE, human: true },
            Army { troops: &[(Troop::Archers, 4)], owner: ME, human: true },
        );
        r.settle();
        let mine = unit_of_troop(&r, Troop::Archers);
        put(&mut r, mine, 20, 40);
        r.field.cells[40 * DIM + 30].surface = surface;
        r.command(ME, &men(&r, &[mine]), Verb::Move, (30, 40), None, false);
        assert_eq!(r.units.get(mine).target_cell != 0, armed, "surface {surface}");
    }
}

/// Ablate the `if ...engaged` guard on clearing `halted` in `run_verb`: the Charge button's charge
/// is undone by a Move.
#[test]
fn a_move_undoes_the_sweeps_charge_but_not_the_charge_buttons() {
    let mut r = duel(&[(Troop::Swordsmen, 4)], &[(Troop::Peasants, 4)]);
    let (mine, foe) = (unit_of_troop(&r, Troop::Swordsmen), unit_of_troop(&r, Troop::Peasants));
    put(&mut r, mine, 20, 40);
    put(&mut r, foe, 60, 40);
    announce(&mut r);
    r.charge_all(ME);
    assert!(r.units.get(mine).halted);
    r.command(ME, &men(&r, &[mine]), Verb::Move, (20, 41), None, false);
    assert!(r.units.get(mine).halted, "FUN_0047A76D's one shot stays");

    let mut swept = duel(&[(Troop::Swordsmen, 4)], &[(Troop::Peasants, 4)]);
    put(&mut swept, mine, 20, 40);
    put(&mut swept, foe, 27, 40);
    announce(&mut swept);
    swept.step();
    assert!(swept.modern.mode(mine).engaged && swept.units.get(mine).halted, "the sweep charged it");
    swept.command(ME, &men(&swept, &[mine]), Verb::Move, (20, 41), None, false);
    assert!(!swept.units.get(mine).halted, "a new order ends the sweep's own charge");
}

/// B278 (#27): fixed, an order off Mop-Up takes the unit back, through the click's `order_full` and
/// the Modern verb. Ablation: the `MopUpIgnoresOrders` test in `order_full`; in `run_verb` (Hold goes only through it).
#[test]
fn a_fixed_mop_up_ends_with_the_next_order() {
    let mut fixed = l2_net::Quirks::FAITHFUL;
    fixed.set_reproduced(l2_net::Quirk::MopUpIgnoresOrders, false);
    for (quirks, halted) in [(l2_net::Quirks::FAITHFUL, true), (fixed, false)] {
        let mut r = duel(&[(Troop::Swordsmen, 4)], &[(Troop::Peasants, 4)]);
        r.ai.quirks = quirks;
        let mine = unit_of_troop(&r, Troop::Swordsmen);
        put(&mut r, mine, 20, 40);
        announce(&mut r);
        r.charge_all(ME);
        r.order_full(mine, 20, 41, None, false, Formation::Keep);
        assert_eq!(r.units.get(mine).halted, halted, "the click");
        r.charge_all(ME);
        r.command(ME, &men(&r, &[mine]), Verb::Move, (20, 41), None, false);
        assert_eq!(r.units.get(mine).halted, halted, "the verb");
        r.charge_all(ME);
        r.command(ME, &men(&r, &[mine]), Verb::Hold, (20, 41), None, false);
        assert_eq!(r.units.get(mine).halted, halted, "hold");
    }
}

/// `g_castleEntered` is one man's step at the cell flagged `0x08` (`Cell_TryEnter` 0x00490A44,
/// 00490000.c:292-295). Ablate `keep ||` in `group_dests`: each unit keeps its offset from the
/// group's centre and neither is sent to the flag's cell.
#[test]
fn a_group_order_at_the_keeps_flag_sends_every_unit_to_its_cell() {
    let mut r = duel(&[(Troop::Swordsmen, 4), (Troop::Pikemen, 4)], &[(Troop::Peasants, 1)]);
    let (a, b) = (unit_of_troop(&r, Troop::Swordsmen), unit_of_troop(&r, Troop::Pikemen));
    put(&mut r, a, 20, 60);
    put(&mut r, b, 50, 60);
    r.siege.is_siege = true;
    r.field.cells[30 * DIM + 40].flags = crate::siege::FLAG_KEEP;
    r.command(ME, &men(&r, &[a, b]), Verb::Move, (40, 30), None, false);
    for unit in [a, b] {
        let u = r.units.get(unit);
        assert_eq!((u.target_x, u.target_y), (40, 30));
    }
}

/// `[I]` ours, #239. The man a reform gave the flag's cell is lost; the unit's next free man is
/// sent within `FLAG_LOOK` frames, not at the next `reTarg` (500, `0x00489401`). Ablation:
/// `self.keep_men_on_the_flag()` out of `modern_sweep`.
#[test]
fn a_modern_unit_ordered_at_the_flag_sends_another_man_when_the_first_is_lost() {
    let mut r = duel(&[(Troop::Swordsmen, 4)], &[(Troop::Peasants, 1)]);
    let mine = unit_of_troop(&r, Troop::Swordsmen);
    let foe = unit_of_troop(&r, Troop::Peasants);
    put(&mut r, mine, 38, 38);
    put(&mut r, foe, 70, 5);
    r.siege.is_siege = true;
    r.field.cells[30 * DIM + 40].flags = crate::siege::FLAG_KEEP;
    r.command(ME, &men(&r, &[mine]), Verb::Move, (40, 30), None, false);
    r.run(crate::unit::REFORM_ON_ORDER as u32 + 2);
    let sent: Vec<usize> = r.members(mine).into_iter().filter(|&m| r.fighters[m].target == (40, 30)).collect();
    assert_eq!(sent.len(), 1, "one man holds the flag's cell");
    let sim = r.fighters[sent[0]].sim;
    r.sim.figures[sim].men = 0;
    r.sim.figures[sim].state = State::Dead;
    r.run(350);
    assert!(r.tick < crate::unit::REFORM_INTERVAL as u32);
    assert!(r.siege.broke_in, "nobody took his place before the next reform");
}

/// `[I]` ours, #492: a man who has just lost his opponent is chasing or done with it (C352), and an enemy still beside him keeps him there.
/// Ablation: `State::Chasing` or `State::Standing` moved to the first `matches!` in `keep_men_on_the_flag`.
#[test]
fn a_modern_man_with_an_enemy_beside_him_is_not_sent_to_the_flag() {
    let states = [State::Chasing, State::Standing];
    for (state, (beside, sent)) in states.into_iter().flat_map(|s| [(s, (true, false)), (s, (false, true))]) {
        let mut r = duel(&[(Troop::Swordsmen, 1)], &[(Troop::Peasants, 1)]);
        let (mine, foe) = (unit_of_troop(&r, Troop::Swordsmen), unit_of_troop(&r, Troop::Peasants));
        put(&mut r, mine, 38, 38);
        put(&mut r, foe, if beside { 39 } else { 70 }, 38);
        r.siege.is_siege = true;
        r.field.cells[30 * DIM + 40].flags = crate::siege::FLAG_KEEP;
        r.command(ME, &men(&r, &[mine]), Verb::Move, (40, 30), None, false);
        let man = r.members(mine)[0];
        let sim = r.fighters[man].sim;
        r.sim.figures[sim].state = state;
        r.tick = 0;
        r.keep_men_on_the_flag();
        assert_eq!(r.fighters[man].target == (40, 30), sent, "{state:?}, enemy beside him: {beside}");
    }
}

/// The rule is the besieger's: a garrison's units keep their shape round the keep. Ablation:
/// the `SIDE_B` test of `group_dests`.
#[test]
fn a_garrisons_group_order_at_the_flag_keeps_its_shape() {
    let mut r = duel(&[(Troop::Peasants, 1)], &[(Troop::Swordsmen, 4), (Troop::Pikemen, 4)]);
    let (a, b) = (unit_of_troop(&r, Troop::Swordsmen), unit_of_troop(&r, Troop::Pikemen));
    put(&mut r, a, 20, 60);
    put(&mut r, b, 50, 60);
    r.siege.is_siege = true;
    r.field.cells[30 * DIM + 40].flags = crate::siege::FLAG_KEEP;
    r.command(FOE, &men(&r, &[a, b]), Verb::Move, (40, 30), None, false);
    let dest = |u: usize| (r.units.get(u).target_x, r.units.get(u).target_y);
    assert_ne!(dest(a), dest(b));
}

/// `[I]` ours, #497: the men of a unit whose chase is over take the queued order. Ablation: `state == State::Standing ||`
/// out of `arrived`.
#[test]
fn men_whose_chase_is_over_take_the_queued_order() {
    let mut r = duel(&[(Troop::Swordsmen, 4)], &[(Troop::Peasants, 1)]);
    let mine = unit_of_troop(&r, Troop::Swordsmen);
    put(&mut r, mine, 20, 40);
    r.command(ME, &men(&r, &[mine]), Verb::Move, (26, 40), None, false);
    r.command(ME, &men(&r, &[mine]), Verb::Move, (26, 46), None, true);
    r.run(crate::unit::REFORM_ON_ORDER as u32 + 2);
    for m in r.members(mine) {
        let sim = r.fighters[m].sim;
        r.sim.figures[sim].state = State::Standing;
        r.fighters[m].target = (60, 60);
    }
    r.run(20);
    assert!(r.modern.mode(mine).queue.is_empty());
    assert_eq!(r.units.get(mine).target_y, 46);
}

/// C388: orders a player queued before leaving are not given to the computer's men. `[D]` ours.
/// Ablation: `modern.modes[u] = Default::default()` in `set_commander`.
#[test]
fn a_departed_players_queued_orders_are_dropped() {
    let mut r = duel(&[(Troop::Swordsmen, 4)], &[(Troop::Peasants, 1)]);
    let mine = unit_of_troop(&r, Troop::Swordsmen);
    put(&mut r, mine, 20, 40);
    r.command(ME, &men(&r, &[mine]), Verb::Move, (26, 40), None, false);
    r.command(ME, &men(&r, &[mine]), Verb::Move, (26, 46), None, true);
    assert_eq!(r.modern.mode(mine).queue.len(), 1);
    r.set_commander(r.units.get(mine).side, false);
    assert!(r.modern.mode(mine).queue.is_empty());
}

/// `[I]` ours, #497: a man whose chase is over is sent at the flag. Ablation: `State::Standing` out of `keep_men_on_the_flag`.
#[test]
fn a_man_whose_chase_is_over_is_sent_at_the_flag() {
    let mut r = duel(&[(Troop::Swordsmen, 1)], &[(Troop::Peasants, 1)]);
    let mine = unit_of_troop(&r, Troop::Swordsmen);
    put(&mut r, mine, 38, 38);
    r.siege.is_siege = true;
    r.field.cells[30 * DIM + 40].flags = crate::siege::FLAG_KEEP;
    r.command(ME, &men(&r, &[mine]), Verb::Move, (40, 30), None, false);
    let m = r.members(mine)[0];
    let sim = r.fighters[m].sim;
    r.sim.figures[sim].state = State::Standing;
    r.fighters[m].target = (60, 60);
    r.tick = 0;
    r.keep_men_on_the_flag();
    assert_eq!((r.sim.figures[sim].state, r.fighters[m].target), (State::Idle, (40, 30)));
}
