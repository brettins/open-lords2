//! `BattleMan_Step`'s engine arm (`0x0048F1DD`) and the castle cells of `Cell_TryEnter`
//! (`0x00490A44`), on a staged field. Each test names the line whose removal turns it red.

use super::*;
use crate::siege::{FLAG_KEEP, FLAG_WALL};

const ENGINES: [Troop; 3] = [Troop::SiegeTowers, Troop::BatteringRams, Troop::Catapults];

fn field() -> BattleRunner {
    BattleRunner::empty(blank_field(), DEFAULT_SEED)
}

fn at(r: &BattleRunner, i: usize) -> (u8, u8) {
    (r.fighters[i].x, r.fighters[i].y)
}

fn until_moved(r: &mut BattleRunner, i: usize) -> (u8, u8) {
    let from = at(r, i);
    for _ in 0..300 {
        r.step();
        if at(r, i) != from {
            break;
        }
    }
    at(r, i)
}

/// `Cell_TryEnterEngineOrtho` (`0x00490FA2`) counts a figure in the edge and answers 2;
/// `FUN_004912EC` (`0x004912EC`) then tries `dir + 1`, whose five cells hold him too, and takes
/// `dir - 1`, writing `+0x195 = 2`. Ablations: `figures += 1` out of `engine_edge` (all three
/// step north); `return Some(down)` out of `engine_side_step` (all three stand).
#[test]
fn a_friend_in_an_engines_leading_edge_turns_it_the_free_way() {
    for troop in ENGINES {
        let mut r = field();
        let engine = stand(&mut r, troop, SIDE_B, 2, false, (40, 50));
        stand(&mut r, Troop::Peasants, SIDE_B, 2, false, (41, 48));
        r.fighters[engine].target = (40, 30);
        r.settle();
        assert_eq!(until_moved(&mut r, engine), (39, 49), "{troop:?}");
        assert_eq!(r.fighters[engine].hand, 2, "{troop:?}");
        // `Dir_FromDelta` (`00480000.c:6423`) aims (39, 49) at (40, 30) north-east, the friend's edge
        // refuses it again and the hand takes north. Ablation, run: `hand = 0` out of `engine_step`'s `Edge::Clear` arm (`:6449`); the hand stays 2
        assert_eq!(until_moved(&mut r, engine), (39, 48), "{troop:?}");
        assert_eq!(r.fighters[engine].hand, 2, "{troop:?}");
        assert_eq!(until_moved(&mut r, engine), (39, 47), "{troop:?}");
        assert_eq!(r.fighters[engine].hand, 2, "{troop:?}");
        assert_eq!(until_moved(&mut r, engine), (40, 46), "{troop:?}");
        assert_eq!(r.fighters[engine].hand, 0, "{troop:?}");
    }
}

/// A 3 x 3 does not pass a gap one cell wide, nor climb a bank two levels high: the edge two
/// rows ahead holds `0x10` (`test al, 0x90`, `0x00491070`) or stands more than a level off
/// (`0x00491023`). Ablations, one row each: the `NO_ENTRY` test of `engine_edge`; its level test.
#[test]
fn no_engine_enters_a_gap_one_cell_wide_or_climbs_two_levels() {
    for troop in ENGINES {
        for bank in [false, true] {
            let mut r = field();
            if bank {
                for x in 39..=41u8 {
                    r.field.cells[cell(x, 45)].elevation = 2;
                }
            } else {
                for x in [39u8, 41] {
                    r.field.cells[cell(x, 45)].flags |= terrain::flag::IMPASSABLE;
                }
            }
            r.rebuild_blocked();
            let engine = stand(&mut r, troop, SIDE_B, 2, false, (40, 50));
            r.fighters[engine].target = (40, 40);
            r.settle();
            for _ in 0..1500 {
                r.step();
                let (x, y) = at(&r, engine);
                let inside = (39..=41).contains(&x) && (44..=46).contains(&y);
                assert!(!(inside && (bank || x == 40)), "{troop:?}, bank {bank}: at ({x}, {y})");
            }
        }
    }
}

/// 6 is the ram's alone (`cmp ecx, 9` at `0x004910A5`): it batters from two cells off, twenty a
/// frame, and the others are refused. Ablation: `Troop::BatteringRams => Edge::Wall`.
#[test]
fn a_ram_batters_the_wall_in_its_edge_and_a_catapult_does_not() {
    for (troop, batters) in [(Troop::BatteringRams, true), (Troop::Catapults, false)] {
        let mut r = field();
        r.field.cells[cell(40, 46)].flags |= FLAG_WALL;
        let engine = stand(&mut r, troop, SIDE_B, 2, false, (40, 48));
        r.fighters[engine].target = (40, 40);
        r.settle();
        r.run(40);
        assert_eq!(r.siege.gate_hits > 0, batters, "{troop:?}: {} hits", r.siege.gate_hits);
        if batters {
            assert_eq!(at(&r, engine), (40, 48));
            assert_eq!(r.siege.gate_hits % crate::siege::RAM_HITS_PER_FRAME, 0);
        }
    }
}

/// `cmp ecx, 3; jge` at `0x0048FAE9`: refused within three cells of its destination, an engine
/// takes where it stands for it, though `FUN_004912EC` found a way. Ablation: the `< 3` block of
/// `engine_step`.
#[test]
fn an_engine_refused_within_three_cells_gives_its_destination_up() {
    let mut r = field();
    let ram = stand(&mut r, Troop::BatteringRams, SIDE_B, 2, false, (40, 50));
    stand(&mut r, Troop::Peasants, SIDE_B, 2, false, (40, 48));
    r.fighters[ram].target = (40, 48);
    r.settle();
    r.run(60);
    assert_eq!((at(&r, ram), r.fighters[ram].target), ((40, 50), (40, 50)));
}

/// The engine leaves have no `0x08` arm (`00490000.c:479-497`): a ram drives over the keep's
/// cell and `g_castleEntered` stays 0. Ablation: `fire::is_engine(troop)` back to towers in
/// `BattleRunner::enter`, which hands the ram to `strike_castle`.
#[test]
fn a_ram_at_the_keeps_cell_does_not_take_the_castle() {
    let mut r = field();
    r.siege.is_siege = true;
    r.field.cells[cell(40, 46)].flags = FLAG_KEEP;
    let ram = stand(&mut r, Troop::BatteringRams, SIDE_B, 2, false, (40, 49));
    r.fighters[ram].target = (40, 46);
    r.settle();
    r.run(400);
    assert_eq!(at(&r, ram), (40, 46));
    assert!(!r.siege.broke_in);
}

/// `Cell_TryEnter` `0x00490A44`: the level test (`:279-284`) and `test al, 0x90` (`0x00490BA0`)
/// stand before `test al, 8` (`0x00490C09`). A besieger's step at the keep's cell takes it; not
/// from two levels down, and not under an engine's mark. Ablations, one row each: the keep arm of
/// `strike_castle`; `!can_step_elevation(..)` in its guard; `self.no_entry(dst)` in its guard.
#[test]
fn a_mans_step_at_the_keeps_cell_takes_it_unless_it_is_two_levels_up_or_marked() {
    for (elevation, mark, taken) in [(0u8, 0u8, true), (2, 0, false), (0, terrain::flag::BLOCKED, false)] {
        let mut r = field();
        r.siege.is_siege = true;
        let keep = cell(40, 46);
        r.field.cells[keep].flags = FLAG_KEEP | mark;
        r.field.cells[keep].elevation = elevation;
        r.rebuild_blocked();
        let man = stand(&mut r, Troop::Swordsmen, SIDE_B, 2, false, (40, 48));
        r.fighters[man].target = (40, 46);
        r.settle();
        r.run(200);
        assert_eq!(r.siege.broke_in, taken, "elevation {elevation}, mark {mark:#x}");
        assert_ne!(at(&r, man), (40, 46), "`return 2`: nobody stands on it");
    }
}

/// `Path_BuildElevation` (`0x00471D30`) gives `Path_Search` cell byte `+4`: a man refused by a
/// bank two levels high is routed round its end. Ablation: `grid.elevation[c] = cell.elevation`
/// in `request_path_with`; the route then crosses the bank and he never leaves its foot.
#[test]
fn a_man_is_routed_round_ground_he_cannot_climb() {
    let mut r = field();
    for x in 30..=50u8 {
        r.field.cells[cell(x, 45)].elevation = 2;
    }
    let man = stand(&mut r, Troop::Peasants, SIDE_B, 2, false, (40, 48));
    r.fighters[man].target = (40, 42);
    r.settle();
    r.run(3000);
    assert_eq!(at(&r, man), (40, 42));
}

/// `+0x195` is saved in the high nibble of the `polar` byte. Ablation: `| self.hand << 4` in
/// `Fighter::encode`.
#[test]
fn an_engines_hand_survives_a_save() {
    use l2_net::{Canonical, Decode, Encode, Reader};
    let mut r = field();
    let tower = stand(&mut r, Troop::SiegeTowers, SIDE_B, 2, false, (40, 50));
    (r.fighters[tower].polar, r.fighters[tower].hand) = (6, 2);
    let mut out = Canonical::recording();
    r.fighters[tower].encode(&mut out);
    let bytes = out.finish().bytes.unwrap();
    let back = Fighter::decode(&mut Reader::new(&bytes)).unwrap();
    assert_eq!((back.polar, back.hand), (6, 2));
}

/// `BattleMan_Step` `00480000.c:6544-6557`: no route to a walled-in destination, so the route is
/// to `Path_NearestReachedNear`'s cell (`0x0047265D`) and the man goes round the bank to the wall.
/// Ablation: the `nearest_reached_near` block of `request_path_with`; he stays south of the bank.
#[test]
fn a_man_with_no_way_in_walks_to_the_nearest_cell_he_can_reach() {
    let mut r = field();
    for x in 25..=55u8 {
        r.field.cells[cell(x, 45)].flags |= terrain::flag::IMPASSABLE;
    }
    for d in 0..=4u8 {
        for (x, y) in [(38 + d, 28), (38 + d, 32), (38, 28 + d), (42, 28 + d)] {
            r.field.cells[cell(x, y)].flags |= terrain::flag::IMPASSABLE;
        }
    }
    r.rebuild_blocked();
    let man = stand(&mut r, Troop::Peasants, SIDE_B, 2, false, (40, 48));
    r.fighters[man].target = (40, 30);
    r.settle();
    r.run(3000);
    let (x, y) = at(&r, man);
    assert!(y < 45 && (x as i32 - 40).abs().max((y as i32 - 30).abs()) <= 4, "he stands at ({x}, {y})");
}
