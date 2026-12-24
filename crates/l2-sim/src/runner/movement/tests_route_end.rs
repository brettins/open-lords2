//! The standing frame of a spent route, `BattleMan_Step` (`0x0048F1DD`, `00480000.c:6422-6430`, `:6604`).

use crate::pathfind::Pos;
use crate::runner::movement::place;
use crate::runner::*;
use crate::Troop;
use l2_net::{Canonical, Decode, Encode, Reader};

fn lone_man(target: (u8, u8), route: Vec<Pos>) -> (BattleRunner, usize) {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 1)], &[(Troop::Pikemen, 1)]);
    let i = (0..r.fighters.len()).find(|&i| r.fighters[i].side == SIDE_A).unwrap();
    place(&mut r, i, 10, 10);
    r.fighters[i].target = target;
    r.fighters[i].path = route;
    (r, i)
}

fn settle_on(r: &mut BattleRunner, i: usize, cell: (u8, u8)) {
    for _ in 0..60 {
        r.step_one(i);
        if (r.fighters[i].x, r.fighters[i].y) == cell {
            return;
        }
    }
    panic!("never settled on {cell:?}");
}

/// `BattleMan_NextPathDir` (`0x00491A34`) answers 8 for a spent route, `onRoute` clears and no step is made [I].
/// Ablation, run: delete the `route_spent` arm in `step_one`; the man begins his next crossing on the first tick.
#[test]
fn a_spent_route_gives_one_standing_frame_before_the_straight_line() {
    let (mut r, i) = lone_man((16, 10), vec![Pos::new(11, 10)]);
    settle_on(&mut r, i, (11, 10));
    assert!(r.fighters[i].route_spent);

    let mut stood = 0;
    while r.fighters[i].route_spent {
        r.step_one(i);
        assert_eq!((r.fighters[i].x, r.fighters[i].y), (11, 10), "no step while the flag is set");
        stood += 1;
        assert!(stood < 100);
    }
    assert!(r.fighters[i].progress.free, "that frame he stands, the crossing over");

    r.step_one(i);
    assert_eq!((r.fighters[i].x, r.fighters[i].y), (12, 10), "the next takes the arm toward the target");
}

fn ticks_to_reach_east(r: &mut BattleRunner, i: usize) -> u32 {
    for n in 1..80 {
        r.step_one(i);
        if r.fighters[i].x == 12 {
            return n;
        }
    }
    panic!("never moved on");
}

/// [V] `00480000.c:3925`: a new target clears `onRoute`, so no frame is spent. Ablation, run: drop `route_spent = false` from `drop_route`.
#[test]
fn dropping_the_route_forgets_the_spent_route() {
    let (mut kept, a) = lone_man((16, 10), vec![Pos::new(11, 10)]);
    let (mut dropped, b) = lone_man((16, 10), vec![Pos::new(11, 10)]);
    settle_on(&mut kept, a, (11, 10));
    settle_on(&mut dropped, b, (11, 10));
    dropped.fighters[b].drop_route();
    assert_eq!(ticks_to_reach_east(&mut kept, a), ticks_to_reach_east(&mut dropped, b) + 1);
}

/// [D] `route_spent` rides bit 6 of the `polar` byte. Ablation, run: drop `| (self.route_spent as u8) << 6` from `encode`.
#[test]
fn a_saved_game_keeps_the_spent_route() {
    let (mut r, i) = lone_man((16, 10), vec![Pos::new(11, 10)]);
    settle_on(&mut r, i, (11, 10));
    let mut out = Canonical::recording();
    r.encode(&mut out);
    let bytes = out.finish().bytes.expect("a recording encoder keeps its bytes");
    let back = BattleRunner::decode(&mut Reader::new(&bytes)).expect("our own bytes");
    assert!(back.fighters[i].route_spent);
    assert_eq!(back.fighters[i].hand, r.fighters[i].hand);
}

/// [I] A spent route on the target gives its standing frame before arrival, `00480000.c:6422`, `:6601`. Ablation, run: put the `route_spent` arm back below the `at_target` arms.
#[test]
fn a_spent_route_on_the_target_gives_a_standing_frame_before_arrival() {
    let (mut r, i) = lone_man((11, 10), vec![Pos::new(11, 10)]);
    settle_on(&mut r, i, (11, 10));
    assert!(r.fighters[i].route_spent);
    for _ in 0..100 {
        r.step_one(i);
        if !r.fighters[i].route_spent {
            break;
        }
    }
    assert!(!r.fighters[i].route_spent, "arrival is not reached while the route is spent");
}

/// [V] `00480000.c:6484`: contact clears `onRoute`. Ablation, run: drop the `drop_route` calls in `step_at_enemy`.
#[test]
fn contact_clears_a_spent_route() {
    let (mut r, i) = lone_man((16, 10), vec![Pos::new(11, 10)]);
    settle_on(&mut r, i, (11, 10));
    let other = (0..r.fighters.len()).find(|&j| r.fighters[j].side == SIDE_B).unwrap();
    r.step_at_enemy(i, other);
    assert!(!r.fighters[i].route_spent);
}
