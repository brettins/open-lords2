#![allow(unused_imports)]
use super::*;
use super::moat::*;
use l2_sim::siege;
use l2_sim::terrain::{id, DIM};
use l2_sim::{BattleRunner, Muster, Troop};

/// `FUN_00496B9F` sets exactly the globals the twenty-thousandth ram hit sets:
#[test]
fn lowering_the_drawbridge_opens_a_way_through_and_tells_the_besieger_so() {
    let mut r = siege_battle(3, 7);
    assert!(r.has_drawbridge(), "a stone castle has one");
    assert!(!r.siege.gate_breached, "and it is shut to begin with");
    let (breach, approach) = (r.ai.breach_score, r.ai.approach_score);

    let bridge_cells =
        r.field.cells.iter().filter(|c| c.flags & siege::FLAG_DRAWBRIDGE != 0).count();
    assert!(bridge_cells > 0);

    assert!(r.lower_drawbridge(), "the bridge comes down");

    assert!(r.siege.drawbridge_down, "DAT_0052AF9C, the latch");
    assert!(r.siege.gate_breached, "_DAT_00569588, the gate is open");
    assert_eq!(r.ai.breach_score - breach, siege::GATE_BREACH_SCORE);
    assert_eq!(r.ai.approach_score - approach, siege::GATE_BREACH_SCORE);
    assert_eq!(
        r.field.cells.iter().filter(|c| c.flags & siege::FLAG_DRAWBRIDGE != 0).count(),
        0,
        "every cell the patch covered had its flags cleared",
    );

    assert!(!r.lower_drawbridge(), "a drawbridge cannot be raised again");
}

/// A table exercised at one input is `docs/decisions.md` C26's shape, so this
/// reads all twenty-eight cells back off the field. The **shape** is what makes
/// the *reading* checkable: fifteen cells carry
/// the filler frame 197 and the other thirteen trace a diagonal in frames
/// 192…198 into the corner nearest the gate. Twenty-eight `i32`s misread as
/// bytes, or bytes misread as `i32`s, would have no shape at all — they would
/// be uniform or they would be noise.
#[test]
fn the_drawbridge_patch_is_seven_by_four_and_drawn_with_the_executables_frames() {
    let mut r = siege_battle(4, 11);
    let anchor = r
        .field
        .cells
        .iter()
        .position(|c| c.flags & siege::FLAG_DRAWBRIDGE != 0)
        .expect("a royal castle has a drawbridge");
    assert!(r.lower_drawbridge());

    let (ax, ay) = (anchor % DIM, anchor / DIM);
    for row in 0..siege::DRAWBRIDGE_ROWS {
        for col in 0..siege::DRAWBRIDGE_COLS {
            let cell = &r.field.cells[(ay + row) * DIM + ax + col];
            assert_eq!(
                cell.gfx,
                siege::DRAWBRIDGE_FRAMES[row * siege::DRAWBRIDGE_COLS + col],
                "frame at row {row} column {col}",
            );
            assert_eq!(cell.surface, siege::SURFACE_GROUND, "row {row} column {col}");
            assert_eq!(cell.flags, 0, "row {row} column {col}");
        }
    }
    assert_eq!((siege::DRAWBRIDGE_ROWS, siege::DRAWBRIDGE_COLS), (7, 4));
    let filler = siege::DRAWBRIDGE_FRAMES.iter().filter(|&&f| f == 197).count();
    assert_eq!(filler, 15, "the filler frame");
    assert_eq!(
        siege::DRAWBRIDGE_FRAMES.iter().filter(|&&f| f != 197).count(),
        13,
        "and thirteen cells that are the bridge itself",
    );
    assert!(
        siege::DRAWBRIDGE_FRAMES.iter().all(|&f| (192..=198).contains(&f)),
        "every frame is in the castle tileset's 192…198 run",
    );
}

/// The original's latch is set *inside* the search's `if`, so a castle with no
/// `0x40` cell leaves `DAT_0052AF9C` clear. It matters because the level-3
/// guard and the search are two separate tests — the first is the button's and
/// the second is the routine's — and only the first is what the shipped
/// `Readme.txt` describes.
#[test]
fn a_castle_with_no_drawbridge_does_not_spend_the_latch() {
    for level in 0..3u8 {
        let mut r = siege_battle(level, 3);
        assert!(!r.has_drawbridge(), "level {level} has no drawbridge");
        assert!(!r.lower_drawbridge(), "level {level}");
        assert!(!r.siege.drawbridge_down, "level {level}: the latch is untouched");
        assert!(!r.siege.gate_breached, "level {level}: and the gate is still shut");
    }
}

#[test]
fn the_lowered_bridge_is_a_way_through_where_the_raised_one_was_a_wall() {
    let mut r = siege_battle(3, 21);
    let bridge: Vec<usize> = r
        .field
        .cells
        .iter()
        .enumerate()
        .filter(|(_, c)| c.flags & siege::FLAG_DRAWBRIDGE != 0)
        .map(|(i, _)| i)
        .collect();
    assert!(!bridge.is_empty(), "a stone castle has a drawbridge");
    assert!(r.lower_drawbridge());
    for cell in bridge {
        let c = r.field.cells[cell];
        assert!(!c.impassable(), "cell {cell} is still blocked");
        assert_eq!(c.flags & (siege::FLAG_WALL | siege::FLAG_DRAWBRIDGE), 0);
        assert_eq!(c.surface, siege::SURFACE_GROUND);
    }
}

fn strong_ai_garrison(level: u8) -> BattleRunner {
    BattleRunner::deploy_siege(
        siege::our_castle(level),
        5,
        Muster { troops: &[(Troop::Peasants, 40u32)], owner: 1, human: true, mercenaries: None },
        Muster { troops: &[(Troop::Knights, 200u32), (Troop::Swordsmen, 200)], owner: 2, human: false, mercenaries: None },
        level,
    )
}

/// An AI garrison past `g_aiSortieThreshold` calls `Siege_LowerDrawbridge` (`0x00496B9F`) and
/// charges out over it (`00480000.c:5950`, `:6012`). Ablation: the `lower_drawbridge` call in
/// `BattleRunner::step`; the bridge stays up and nobody leaves.
#[test]
fn an_ai_garrison_that_sallies_lowers_its_drawbridge_and_gets_out() {
    let mut r = strong_ai_garrison(3);
    let bridge = r.field.cells.iter().rposition(|c| c.flags & siege::FLAG_DRAWBRIDGE != 0).unwrap() / DIM;
    let scores = (r.ai.approach_score, r.ai.breach_score);
    while !r.siege.drawbridge_down {
        r.step();
        assert!(r.tick < 1_000, "no sortie, advantage {}", r.ai.strength_advantage);
    }
    assert!(!r.has_drawbridge());
    let up = siege::GATE_BREACH_SCORE;
    assert_eq!((r.ai.approach_score, r.ai.breach_score), (scores.0 + up, scores.1 + up), "once");
    let out = |r: &BattleRunner| r.fighters.iter().any(|f| f.side == l2_sim::SIDE_A && f.y as usize > bridge);
    assert!(!out(&r), "nobody is out before the bridge is down");
    while !out(&r) {
        r.step();
        assert!(r.tick < 5_000, "nobody left the castle");
    }
}

/// `g_castleLevel < 3` returns first (`00490000.c:2697-2700`): no patch, no score. Ablation: a `+= 4`
/// on `breach_score` in `sortie`.
#[test]
fn a_sortie_from_a_castle_without_a_drawbridge_scores_nothing() {
    let mut r = strong_ai_garrison(1);
    // The failed-assault arm of Battle_CheckOutcome 0x00477DFC scores on the first frame.
    r.step();
    let breach = r.ai.breach_score;
    let charging = |r: &BattleRunner| r.ai.last_action.contains(&l2_sim::ai::Action::Charge);
    while !charging(&r) {
        r.step();
        assert!(r.tick < 1_000, "no sortie, advantage {}", r.ai.strength_advantage);
    }
    r.step();
    assert!(!r.siege.drawbridge_down && !r.ai.gate_open);
    assert_eq!(r.ai.breach_score, breach);
}

/// `UnitOrder_SiegeAttRam` (`0x0048DFBB`) reads `_DAT_00569588`, whoever opened the gate. Ablation:
/// the `gate_open` line of `recount_siege`; the rams go on seeing it shut.
#[test]
fn the_rams_are_told_of_a_gate_the_garrison_opened_by_hand() {
    let mut r = siege_battle(3, 7);
    r.step();
    assert!(!r.ai.gate_open);
    assert!(r.lower_drawbridge());
    r.step();
    assert!(r.ai.gate_open);
}

/// `flags2 |= 1; flags2 &= 0xE3` (`00490000.c:2723-2724`): the patch is drawn from the first sheet.
/// Ablation: the `flags2` line of `siege::lower_drawbridge`.
#[test]
fn the_lowered_bridge_is_drawn_from_the_first_tile_sheet() {
    let mut r = siege_battle(3, 7);
    r.field.cells.iter_mut().for_each(|c| c.flags2 |= l2_sim::terrain::tileset::SECOND);
    let at = siege::lower_drawbridge(&mut r.field, &mut r.siege).unwrap();
    for i in 0..siege::DRAWBRIDGE_ROWS * siege::DRAWBRIDGE_COLS {
        let c = &r.field.cells[at + i / siege::DRAWBRIDGE_COLS * DIM + i % siege::DRAWBRIDGE_COLS];
        assert_eq!(c.flags2 & l2_sim::terrain::tileset::MASK, 0, "cell {i} of the patch");
    }
}
