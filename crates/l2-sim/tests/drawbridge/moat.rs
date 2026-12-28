#![allow(unused_imports)]
use super::*;
use super::drawbridge::*;
use l2_sim::siege;
use l2_sim::terrain::{id, DIM};
use l2_sim::{BattleRunner, Muster, Troop};

#[test]
fn filling_a_moat_cell_scores_the_approach_and_bills_only_the_digging() {
    let mut r = siege_battle(3, 5);
    let cell = r
        .field
        .cells
        .iter()
        .position(|c| c.surface == siege::SURFACE_WATER)
        .expect("a Norman keep has a moat");
    assert_eq!(r.field.cells[cell].terrain, 0, "FUN_0046C7FC(0) at 0x0047E254");
    assert_eq!(siege::MOAT_FILL_STEPS, 15, "so fifteen loads");

    let score = siege::fill_moat_cell(&mut r.field, &mut r.siege, cell);
    assert_eq!(r.siege.moat_filled, 1, "DAT_0057A0D8");
    assert_eq!(r.siege.wall_damage, 0, "and not a stick of wood is owed");
    assert_eq!(r.field.cells[cell].surface, siege::SURFACE_FILLED);
    assert_eq!(r.field.cells[cell].flags, 0, "it is walkable now");
    assert_eq!(r.field.cells[cell].terrain, 0, "Moat_Fill 0x0047DD86 writes no byte +0");

    let want = siege::orthogonal_neighbours(cell)
        .filter(|&n| {
            matches!(
                r.field.cells[n].surface,
                siege::SURFACE_GROUND | siege::SURFACE_BAILEY | siege::SURFACE_RAMPART_WALK
            )
        })
        .count() as i32;
    assert_eq!(score, want);
}


/// `Moat_Fill` (`0x0047DD86`, `00470000.c:5903-5917`) re-tiles every surface-2 cell out of `0x004D7610`, on counters
/// that keep their count. Ablation: drop `retile_water` from `fill_moat_cell` and the banks stay 0xA0 to 0xA7;
/// start `WaterCounters` at zero and the last assert reads 0xA1 (#552).
#[test]
fn water_beside_a_filled_cell_gets_a_bank() {
    let mut field = l2_sim::runner::blank_field();
    let at = |x: usize, y: usize| y * DIM + x;
    for y in 30..=40 {
        for x in 30..=40 {
            let c = &mut field.cells[at(x, y)];
            (c.surface, c.gfx) = (siege::SURFACE_WATER, 0xA0);
        }
    }
    let mut s = siege::SiegeState::castle(4);
    siege::fill_moat_cell(&mut field, &mut s, at(35, 35));
    let gfx = |f: &l2_sim::terrain::Battlefield, x, y| f.cells[at(x, y)].gfx;
    let entry = |base: u8, n: u8| base..base + n;
    assert!(entry(0xA8, 4).contains(&gfx(&field, 35, 36)), "entry 1: north is ground");
    assert!(entry(0xAE, 4).contains(&gfx(&field, 34, 35)), "entry 2: east is ground");
    assert!(entry(0xB4, 4).contains(&gfx(&field, 35, 34)), "entry 3: south is ground");
    assert!(entry(0xBA, 4).contains(&gfx(&field, 36, 35)), "entry 4: west is ground");
    assert_eq!(
        [(34, 36), (34, 34), (36, 34), (36, 36)].map(|(x, y)| gfx(&field, x, y)),
        [0xD7, 0xD8, 0xD9, 0xDA],
        "entries 42 to 45: one corner is ground",
    );
    assert_eq!(field.cells[at(35, 35)].gfx, 0, "0xA0 & 0x0F");
    // 72 cells on entry 0 of 8 variants after one fill, from 0: the first shows 1, the last 0.
    assert_eq!((gfx(&field, 31, 31), gfx(&field, 39, 39)), (0xA1, 0xA0));

    // Two apart, so no cell is on both rings: 72 - 9 = 63 cells take entry 0, and the count goes 0 -> 7.
    siege::fill_moat_cell(&mut field, &mut s, at(35, 38));
    assert_eq!((gfx(&field, 31, 31), gfx(&field, 39, 39)), (0xA1, 0xA7));
    siege::fill_moat_cell(&mut field, &mut s, at(32, 35));
    assert_eq!(gfx(&field, 31, 31), 0xA0, "the count goes on from 7");
}


/// This is the state-9 handler, and what
/// it drives is the whole chain the moat needed and did not have: a unit
/// ordered at the water, every one of its figures in state 9,
/// `BattleMan_Step`'s state-9 arm latching the cell that stopped them, fifteen
/// loads at 101 frames each, and `FUN_0047DD86` at the end of it.
#[test]
fn a_man_ordered_onto_the_moat_shovels_it_full_over_fifteen_loads() {
    assert_eq!(siege::MOAT_TICKS_PER_LOAD_HUMAN, 100);
    assert_eq!(siege::MOAT_TICKS_PER_LOAD_AI, 0x50);
    let loads = u32::from(siege::MOAT_FILL_STEPS);
    assert_eq!(loads, 15, "the counter starts at 0 (0x0047E254) and runs to 15");

    let attacker = [(Troop::Peasants, 200u32)];
    // Swordsmen, not archers: a garrison that shoots kills the diggers, and
    // this test measures the digging.
    let defender = [(Troop::Swordsmen, 40u32)];
    let mut r = BattleRunner::deploy_siege(
        siege::our_castle(3),
        17,
        Muster { troops: &attacker, owner: 1, human: true, mercenaries: None },
        Muster { troops: &defender, owner: 2, human: false, mercenaries: None },
        3,
    );
    let moat = r
        .field
        .cells
        .iter()
        .enumerate()
        .filter(|(_, c)| c.surface == siege::SURFACE_WATER)
        .map(|(i, _)| i)
        .max_by_key(|i| i / DIM)
        .expect("a moat");
    let (mx, my) = ((moat % DIM) as u8, (moat / DIM) as u8);
    r.order_side(l2_sim::SIDE_B, mx, my);

    // **Every figure of the unit is in state 9**, not only the ones whose slot
    // happens to be wet — that is `DAT_00553FE4` being the *unit's* destination
    //, and it is what a check on the slot could never
    let filling = r
        .fighters
        .iter()
        .filter(|f| r.sim.figures[f.sim].state == l2_sim::figure::State::FillingMoat)
        .count();
    assert!(filling > 1, "only {filling} figure(s) went to the ditch");

    // Every man at a cell adds his own loads to its one counter (`BattleMan_StateFillMoat`, `0x00483FE1`), so the
    // charge is counted in man-frames of digging, not elapsed frames, less those spent on loads not yet dropped.
    let mut dug = std::collections::BTreeMap::<u32, u32>::new();
    let mut on_shovel = std::collections::BTreeMap::<u32, u32>::new();
    let mut loaded = std::collections::BTreeMap::<u32, u32>::new();
    let mut ticks = 0;
    while r.siege.moat_filled == 0 && ticks < 6_000 {
        on_shovel.clear();
        for f in &r.fighters {
            if let Some(cell) = f.moat_cell {
                *dug.entry(cell).or_default() += 1;
                *on_shovel.entry(cell).or_default() += u32::from(f.moat_load) + 1;
                loaded.insert(cell, u32::from(r.field.cells[cell as usize].terrain));
            }
        }
        r.step();
        ticks += 1;
    }
    assert!(r.siege.moat_filled > 0, "the ditch was never filled");
    let cell = *dug
        .keys()
        .find(|&&c| r.field.cells[c as usize].surface == siege::SURFACE_FILLED)
        .expect("a cell of ditch became ground");
    // `loaded` is read before the filling frame, so it may hold fourteen.
    assert!((loads - 1..=loads).contains(&loaded[&cell]), "filled after {} loads", loaded[&cell]);
    assert_eq!(
        dug[&cell] - on_shovel[&cell],
        loaded[&cell] * (u32::from(siege::MOAT_TICKS_PER_LOAD_HUMAN) + 1),
        "man-frames for {} loads",
        loaded[&cell],
    );

    // **And they go and fill the next one.** `FUN_004926FB` retargets a figure
    // that has finished a cell at the nearest water within nineteen, so a unit
    // sent at the ditch digs its way along it; only when there is none left
    // within reach does it drop back to state 5 and become soldiers again.
    let one = r.siege.moat_filled;
    for _ in 0..3_000 {
        r.step();
    }
    assert!(
        r.siege.moat_filled > one,
        "the men stopped at the first cell: {} filled after three thousand more frames",
        r.siege.moat_filled,
    );
}

#[test]
fn the_moat_and_the_wall_are_two_accumulators_and_only_one_costs_material() {
    let mut r = siege_battle(3, 9);
    assert!(!r.castle_damage().any());

    let cells: Vec<usize> = r
        .field
        .cells
        .iter()
        .enumerate()
        .filter(|(_, c)| c.surface == siege::SURFACE_WATER)
        .map(|(i, _)| i)
        .take(3)
        .collect();
    for c in cells {
        siege::fill_moat_cell(&mut r.field, &mut r.siege, c);
    }
    let d = r.castle_damage();
    assert_eq!(d.moat_filled, 3);
    assert_eq!(d.wall_damage, 0);
    assert!(d.any(), "and the bookkeeper now has something to bill");
}

/// The round trip: what a siege leaves is what the next assault on the same
/// castle picks up — `Siege_RestoreCastleDamage`, the last statement but one of
/// `Battlefield_BuildCastle`.
#[test]
fn a_castle_carries_its_scars_into_the_next_assault() {
    let mut first = siege_battle(3, 13);
    assert!(first.lower_drawbridge());
    let cell = first
        .field
        .cells
        .iter()
        .position(|c| c.surface == siege::SURFACE_WATER)
        .expect("a moat");
    siege::fill_moat_cell(&mut first.field, &mut first.siege, cell);
    let left = first.castle_damage();
    assert!(left.any() && left.gate_open);

    let mut second = siege_battle(3, 13);
    assert!(!second.siege.gate_breached, "a fresh battle starts with the gate shut");
    second.restore_castle_damage(left);
    assert!(second.siege.gate_breached, "and the last siege's open gate comes back");
    assert_eq!(second.siege.moat_filled, left.moat_filled);
    assert_eq!(second.ai.approach_score, left.approach_score);
}

