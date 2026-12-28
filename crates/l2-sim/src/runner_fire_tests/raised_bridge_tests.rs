//! `Cell_TryEnter` (`0x00490A44`) answers 0 for a cell flagged `0x40`, a raised drawbridge, whoever
//! asks; `BattleMan_Step` (`0x0048F1DD`) treats that 0 as a refusal. Each test names its ablation.

use super::*;
use crate::siege::{SURFACE_DRAWBRIDGE, FLAG_DRAWBRIDGE};

/// A cliff along row 40, open only at the bridge on x 38..=41, and at x 60 when `detour`.
fn gate(detour: bool) -> BattleRunner {
    let mut field = blank_field();
    for x in 0..DIM as u8 {
        let c = &mut field.cells[cell(x, 40)];
        if (38..=41).contains(&x) {
            c.flags = FLAG_DRAWBRIDGE;
            c.surface = SURFACE_DRAWBRIDGE;
        } else if !(detour && x == 60) {
            c.flags = terrain::flag::IMPASSABLE;
        }
    }
    let mut r = BattleRunner::empty(field, DEFAULT_SEED);
    r.siege.is_siege = true;
    r.siege.castle_level = 3;
    r.rebuild_blocked();
    r
}

fn sent(r: &mut BattleRunner, side: Side, from: (u8, u8), to: (u8, u8)) -> usize {
    let man = stand(r, Troop::Swordsmen, side, if side == SIDE_B { 2 } else { 1 }, true, from);
    r.fighters[man].target = to;
    r.settle();
    man
}

/// The frame the man is on `to`, and whether he ever stood on `0x40`.
fn walk(r: &mut BattleRunner, man: usize, to: (u8, u8), frames: u32) -> (Option<u32>, bool) {
    let mut on_bridge = false;
    for t in 0..frames {
        r.step();
        let at = (r.fighters[man].x, r.fighters[man].y);
        on_bridge |= r.field.cells[cell(at.0, at.1)].flags & FLAG_DRAWBRIDGE != 0;
        if at == to {
            return (Some(t), on_bridge);
        }
    }
    (None, on_bridge)
}

/// `00490000.c:287-309`: `flags & 0x40` is 0 for side 0 and side 4 alike.
/// Ablation: `| crate::siege::FLAG_DRAWBRIDGE` out of `Cell::path_blocked`.
#[test]
fn neither_side_steps_onto_a_raised_drawbridge() {
    for (side, from, to) in [(SIDE_B, (40, 45), (40, 35)), (SIDE_A, (40, 35), (40, 45))] {
        let mut r = gate(false);
        let man = sent(&mut r, side, from, to);
        assert_eq!(walk(&mut r, man, to, 3000), (None, false), "side {side}");
    }
}

/// `Path_BuildTerrainTemplate` (`0x00471C1F`) writes 999 for `0x40`, and the refused man asks for a
/// route (`00480000.c:6463`, `:6512`): he goes round. Ablation: the same line; he crosses the bridge.
#[test]
fn a_man_refused_at_the_bridge_takes_the_way_round() {
    let mut r = gate(true);
    let man = sent(&mut r, SIDE_B, (40, 45), (40, 35));
    let (arrived, on_bridge) = walk(&mut r, man, (40, 35), 3000);
    assert!(arrived.is_some() && !on_bridge, "{arrived:?}, on the bridge: {on_bridge}");
}

/// `Siege_LowerDrawbridge` (`0x00496B9F`) and `Wall_Smash` (`0x0049694F`) both zero the flags and
/// rebuild the path template. Ablations: the `self.blocked[c] =` loop of `lower_drawbridge`;
/// `self.rebuild_blocked()` in `wall_blow`.
#[test]
fn a_lowered_or_smashed_drawbridge_lets_both_sides_through() {
    for smashed in [false, true] {
        for (side, from, to) in [(SIDE_B, (40, 48), (40, 35)), (SIDE_A, (40, 35), (40, 48))] {
            let mut r = gate(false);
            if smashed {
                r.siege.gate_hits = crate::siege::GATE_HITS;
                let ram = stand(&mut r, Troop::BatteringRams, SIDE_B, 2, false, (40, 42));
                r.ram_gate(ram);
                r.sim.figures[r.fighters[ram].sim].owner = 0;
                r.fighters.pop();
                r.occupant[cell(40, 42)] = None;
                r.field.mark_engine(40, 42, false);
            } else {
                assert!(r.lower_drawbridge());
            }
            let man = sent(&mut r, side, from, to);
            let (arrived, _) = walk(&mut r, man, to, 3000);
            assert!(arrived.is_some(), "smashed {smashed}, side {side}");
        }
    }
}

/// `Cell_TryEnterEngineOrtho` (`0x00490FA2`, `00490000.c:485`): 6 for the ram, 2 for the others.
/// Ablation: `| crate::siege::FLAG_DRAWBRIDGE` out of `engine_edge`.
#[test]
fn a_ram_batters_the_raised_drawbridge_and_no_engine_crosses_it() {
    for (troop, batters) in
        [(Troop::BatteringRams, true), (Troop::Catapults, false), (Troop::SiegeTowers, false)]
    {
        let mut r = gate(false);
        let engine = stand(&mut r, troop, SIDE_B, 2, false, (40, 44));
        r.fighters[engine].target = (40, 30);
        r.settle();
        r.run(200);
        assert_eq!(r.siege.gate_hits > 0, batters, "{troop:?}: {} hits", r.siege.gate_hits);
        assert!(r.fighters[engine].y >= 42, "{troop:?} at row {}", r.fighters[engine].y);
    }
}

/// `FUN_00496155` (`00490000.c:2349`) looks for a man's first cell with `0x90` alone.
/// Ablation: `self.no_entry(i)` for `impassable()` in `free_cell_near`.
#[test]
fn a_man_may_be_placed_on_a_raised_drawbridge() {
    let r = gate(false);
    assert_eq!(r.free_cell_near(40, 40), Some((40, 40)));
}
