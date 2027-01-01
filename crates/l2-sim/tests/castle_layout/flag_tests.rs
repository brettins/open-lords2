//! The keep's flag, on the castles `stnfield.pl8` ships: one besieger's step at the cell flagged
//! `0x08` sets `g_castleEntered` (`Cell_TryEnter` `0x00490A44`, `00490000.c:292-295`) and
//! `Battle_CheckOutcome` (`0x00477DFC`, `00470000.c:3344-3347`) ends the siege for army A.

use super::*;
use l2_sim::castle::{self, CastleSheets};
use l2_sim::siege::FLAG_KEEP;
use l2_sim::terrain::DIM;
use l2_sim::{BattleRunner, End, Muster, Troop, Verb, SIDE_A, SIDE_B};

const FRAMES: u32 = 20_000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Controls {
    Classic,
    Modern,
}

struct Siege {
    r: BattleRunner,
    flag: (u8, u8),
    army: Vec<u8>,
    foot: Vec<u8>,
}

const GARRISON: &[(Troop, u32)] = &[(Troop::Archers, 60), (Troop::Swordsmen, 30)];

fn siege(s: &CastleSheets, level: u8, garrison: &[(Troop, u32)]) -> Siege {
    siege_by(s, level, garrison, 300)
}

fn siege_by(s: &CastleSheets, level: u8, garrison: &[(Troop, u32)], swordsmen: u32) -> Siege {
    let sheet = s.get(level).unwrap();
    let field = castle::build(level, sheet);
    let k = field.cells.iter().position(|c| c.flags & FLAG_KEEP != 0).expect("a keep");
    let r = BattleRunner::deploy_siege_on_sheet(
        field,
        &castle::tables(sheet),
        77,
        Muster {
            troops: &[(Troop::Swordsmen, swordsmen), (Troop::Archers, 100), (Troop::BatteringRams, 2)],
            owner: 1,
            human: true,
            mercenaries: None,
        },
        Muster {
            troops: garrison,
            owner: 2,
            human: true,
            mercenaries: None,
        },
        level,
    );
    let of = |keep: &dyn Fn(Troop) -> bool| -> Vec<u8> {
        (0..r.fighters.len())
            .filter(|&i| r.fighters[i].side == SIDE_B && keep(r.fighters[i].troop))
            .map(|i| i as u8)
            .collect()
    };
    let (army, foot) = (of(&|_| true), of(&|t| t == Troop::Swordsmen));
    Siege { r, flag: ((k % DIM) as u8, (k / DIM) as u8), army, foot }
}

fn order(s: &mut Siege, controls: Controls, men: &[u8]) {
    let (x, y) = s.flag;
    match controls {
        Controls::Classic => {
            s.r.clear_selection(1);
            for &m in men {
                s.r.select_figure(m as usize, 1);
            }
            assert!(s.r.order_selected(1, x, y, None, false));
        }
        Controls::Modern => assert!(s.r.command(1, men, Verb::Move, (x, y), None, false).is_some()),
    }
}

/// The whole army is sent at the flag, rams and all; once the gate is open the swordsmen are sent
/// again. The frame the keep is entered, if it is.
fn storm(s: &CastleSheets, level: u8, controls: Controls, swordsmen: u32) -> Option<u32> {
    let mut b = siege_by(s, level, GARRISON, swordsmen);
    let army = b.army.clone();
    order(&mut b, controls, &army);
    let mut again = false;
    while b.r.tick < FRAMES {
        b.r.run(250);
        if b.r.siege.broke_in {
            return Some(b.r.tick);
        }
        if b.r.siege.gate_breached && !again {
            again = true;
            let alive = |m: &u8| b.r.sim.figures[b.r.fighters[*m as usize].sim].is_alive();
            let foot: Vec<u8> = b.foot.iter().copied().filter(alive).collect();
            order(&mut b, controls, &foot);
        }
    }
    None
}

/// Issue #239, levels 0 to 2 (3 and 4 open on a moat the scenario does not fill). On
/// 9239a258 Classic is red at levels 0 and 1, a ram parked beside the keep with its `0x80` over
/// the way in; the one-cell engine step that put it there is gone, so no line here ablates to it.
/// Ablation: a cell beside `at` in `group_dests`' `dests`, and Modern is red.
#[test]
fn men_ordered_to_the_flag_take_the_keep_with_rams_in_the_order() {
    let s = sheets!();
    let mut missed = Vec::new();
    for level in 0..=2u8 {
        for controls in [Controls::Classic, Controls::Modern] {
            // Classic at level 1 takes the keep with 116 armies in 160 (C405): the first of four to do it counts.
            let armies: &[u32] = if controls == Controls::Classic && level == 1 { &[300, 280, 260, 240] } else { &[300] };
            match armies.iter().find_map(|&n| storm(&s, level, controls, n)) {
                Some(frame) => eprintln!("level {level} {controls:?}: the keep at frame {frame}"),
                None => missed.push((level, controls)),
            }
        }
    }
    assert!(missed.is_empty(), "no man stepped at the flag in {FRAMES} frames: {missed:?}");
}

/// Modern controls, one selected soldier (issue 201): the rams are sent at the gate, and once it
/// is open one swordsman at the flag. `units_of_men` makes him a unit of one and
/// `Formation_FindNearbySlot` (`0x0048A38E`) hands him the flag's cell. Ablation: the keep arm out
/// of `BattleRunner::strike_castle`. Level 2 has a second gate, which one figure does not live to
/// batter down (5,000 hits at one a frame, `g_wallHitsRampart`).
#[test]
fn one_selected_soldier_takes_the_keep() {
    let s = sheets!();
    for level in 0..=1u8 {
        let mut b = siege(&s, level, &[(Troop::Archers, 4)]);
        let gate = (0..DIM * DIM)
            .rev()
            .find(|&c| b.r.field.cells[c].flags & l2_sim::siege::FLAG_WALL != 0)
            .expect("a gate");
        let rams: Vec<usize> = b
            .army
            .iter()
            .map(|&m| m as usize)
            .filter(|&m| b.r.fighters[m].troop == Troop::BatteringRams)
            .collect();
        let home = (b.r.fighters[rams[0]].x, b.r.fighters[rams[0]].y);
        let send_rams = |b: &mut Siege, to: (u8, u8)| {
            b.r.clear_selection(1);
            for &m in &rams {
                b.r.select_figure(m, 1);
            }
            assert!(b.r.order_selected(1, to.0, to.1, None, false));
        };
        send_rams(&mut b, ((gate % DIM) as u8, (gate / DIM) as u8));
        while !b.r.siege.gate_breached {
            b.r.run(250);
            assert!(b.r.tick < FRAMES, "level {level}: the gate stands");
        }
        // Path_BuildTerrainTemplate 0x00471C1F reads 0x10 and 0x40, never an engine's 0x80: a ram
        // left in the breach stops the man whose route crosses it, so the rams go home first.
        send_rams(&mut b, home);
        b.r.run(1500);
        let man = b.foot[0];
        order(&mut b, Controls::Modern, &[man]);
        while !b.r.siege.broke_in {
            b.r.run(250);
            let f = &b.r.fighters[man as usize];
            assert!(
                b.r.tick < FRAMES,
                "level {level}: the man is at ({}, {}), {:?}, the flag at {:?}; rampart hits {}",
                f.x,
                f.y,
                b.r.sim.figures[f.sim].state,
                b.flag,
                b.r.siege.rampart_hits
            );
        }
    }
}

/// `Battle_CheckOutcome` `0x00477DFC`: `g_castleEntered` credits army A with the garrison
/// standing. Ablation: `self.siege.broke_in = true` out of `BattleRunner::strike_castle`.
#[test]
fn the_flag_ends_a_siege_with_the_garrison_alive() {
    let s = sheets!();
    let mut b = siege(&s, 0, GARRISON);
    let army = b.army.clone();
    order(&mut b, Controls::Classic, &army);
    let end = loop {
        b.r.run(250);
        if let Some(c) = b.r.conclusion() {
            break c;
        }
        assert!(b.r.tick < FRAMES, "no end in {FRAMES} frames");
        if b.r.tick % 2000 == 0 {
            let foot = b.foot.clone();
            order(&mut b, Controls::Classic, &foot);
        }
    };
    assert_eq!((end.winner, end.cause), (SIDE_B, End::BrokeIn));
    assert!(b.r.men_of_side(SIDE_A) > 0, "the garrison stands");
}

/// One Modern order at the flag for the whole army, an AI garrison of archers on the walls, no second order
/// (#239's close-out run); the defenders left when the flag falls, 0 when it never does.
fn one_modern_order_at_the_flag(s: &CastleSheets, rams: u32, (swords, peasants, garrison): (u32, u32, u32)) -> u32 {
    let level = 0;
    let sheet = s.get(level).unwrap();
    let field = castle::build(level, sheet);
    let k = field.cells.iter().position(|c| c.flags & FLAG_KEEP != 0).expect("a keep");
    let r = BattleRunner::deploy_siege_on_sheet(
        field,
        &castle::tables(sheet),
        77,
        Muster {
            troops: &[
                (Troop::Swordsmen, swords),
                (Troop::Archers, 80),
                (Troop::Peasants, peasants),
                (Troop::BatteringRams, rams),
                (Troop::SiegeTowers, 1),
            ],
            owner: 1,
            human: true,
            mercenaries: None,
        },
        Muster {
            troops: &[(Troop::Archers, garrison)],
            owner: 2,
            human: false,
            mercenaries: None,
        },
        level,
    );
    let army: Vec<u8> =
        (0..r.fighters.len()).filter(|&i| r.fighters[i].side == SIDE_B).map(|i| i as u8).collect();
    let mut b = Siege { r, flag: ((k % DIM) as u8, (k / DIM) as u8), army: army.clone(), foot: Vec::new() };
    order(&mut b, Controls::Modern, &army);
    while !b.r.siege.broke_in {
        b.r.run(1);
        if b.r.tick >= FRAMES || b.r.men_of_side(SIDE_B) == 0 {
            return 0;
        }
    }
    b.r.men_of_side(SIDE_A)
}

/// The mean of 160 armies. Sizes a few swordsmen apart fight much the same battle: 80 to 199 swordsmen against one
/// garrison put the zeros in runs of neighbours (170 to 176, 193 to 199), so peasants and garrison vary too.
fn mean_left(rams: u32) -> Option<u32> {
    let sheets = layouts(l2_testkit::install_dir())?;
    let left = |peasants: u32| -> u32 {
        let sizes = (80..200).step_by(12).flat_map(|swords| [130, 145, 160, 175].map(|garrison| (swords, peasants, garrison)));
        sizes.map(|size| one_modern_order_at_the_flag(&sheets, rams, size)).sum()
    };
    let sum: u32 = std::thread::scope(|t| {
        let runs = [50, 65, 80, 95].map(|peasants| {
            let left = &left;
            t.spawn(move || left(peasants))
        });
        runs.into_iter().map(|run| run.join().unwrap()).sum()
    });
    Some(sum / 160)
}

/// 89 left. Ablation: `self.keep_men_on_the_flag()` out of `modern_sweep`; 75 left.
#[test]
fn one_modern_order_takes_the_flag_with_the_garrison_standing() {
    let _ = sheets!();
    let left = mean_left(0).expect("sheets");
    assert!(left >= 83, "the flag fell with {left} defenders left, the mean of 160 armies");
}

/// The army #239's close-out fielded, a ram and a tower: 92 left. The ablation above leaves 79.
#[test]
fn one_modern_order_with_a_ram_takes_the_flag_with_the_garrison_standing() {
    let _ = sheets!();
    let left = mean_left(1).expect("sheets");
    assert!(left >= 81, "the flag fell with {left} defenders left, the mean of 160 armies");
}
