//! State 6, `BattleMan_StateAttackWall` (`0x00483A88`): a man at a castle wall, hit by hit.

use crate::figure::{Resume, State};
use crate::runner::movement::place;
use crate::runner::*;
use crate::siege::{FLAG_WALL, SURFACE_WALL};
use crate::Troop;

pub(in crate::runner) fn wall(r: &mut BattleRunner, x: usize, y: usize) {
    let c = y * DIM + x;
    r.field.cells[c].surface = SURFACE_WALL;
    r.field.cells[c].flags |= FLAG_WALL;
    r.sync_cell(c);
}

/// One besieger at (20, 20) sent to `target`, and a wall cell at each of `walls`.
fn at_wall(walls: &[(usize, usize)], target: (u8, u8)) -> (BattleRunner, usize) {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Pikemen, 1)], &[(Troop::Swordsmen, 1)]);
    r.siege.is_siege = true;
    let man = r.fighters.iter().position(|f| f.side == SIDE_B).unwrap();
    place(&mut r, man, 20, 20);
    for &(x, y) in walls {
        wall(&mut r, x, y);
    }
    r.fighters[man].target = target;
    (r, man)
}

fn hits(r: &mut BattleRunner, man: usize, frames: usize) -> Vec<u32> {
    (0..frames)
        .map(|_| {
            let before = r.siege.gate_hits;
            r.step_one(man);
            r.siege.gate_hits - before
        })
        .collect()
}

pub(in crate::runner) fn state(r: &BattleRunner, man: usize) -> State {
    r.sim.figures[r.fighters[man].sim].state
}

/// `BattleMan_Step` (`00480000.c:6436-6440`) writes state 6 and no hit; the handler hits on every later frame.
/// Ablation: `self.batter(..)` called in `strike_castle` too, and the first frame hits.
#[test]
fn a_man_at_a_wall_hits_on_every_frame_after_the_one_he_meets_it() {
    let (mut r, man) = at_wall(&[(20, 19)], (20, 15));
    assert_eq!(hits(&mut r, man, 8), [0, 1, 1, 1, 1, 1, 1, 1]);
    assert_eq!(state(&r, man), State::AttackingWall(Resume::Idle));
}

/// The neighbour test reads his own four neighbours (`0x00483BB6`, `0x00483C0F`, `0x00483C69` push his
/// `cellOffset`), so a wall at his corner lets him go after each hit. Ablation: test the three cells north of him.
#[test]
fn a_man_who_meets_a_wall_corner_to_corner_hits_every_other_frame() {
    let (mut r, man) = at_wall(&[(21, 19)], (25, 15));
    assert_eq!(hits(&mut r, man, 8), [0, 1, 0, 1, 0, 1, 0, 1]);
}

/// `BattleMan_NextPathDir` (`0x00491A34`, `00490000.c:814`) spends the waypoint a wall stands on. Ablation:
/// `spend_waypoint` out of `strike_castle`, and he is still going for (21, 19).
#[test]
fn a_man_on_a_route_uses_up_the_waypoint_the_wall_stands_on() {
    let (mut r, man) = at_wall(&[(21, 19)], (20, 15));
    r.fighters[man].path = vec![Pos::new(20, 18), Pos::new(20, 19), Pos::new(21, 19)];
    assert_eq!(hits(&mut r, man, 3), [0, 1, 0]);
    assert_eq!((r.fighters[man].x, r.fighters[man].y), (20, 19), "he steps for the waypoint after it");
}

/// The same line lowers `pathLength` whether or not the waypoint is the next cell. Ablation: spend it only when it
/// is the cell tried, and (22, 18) is never spent.
#[test]
fn each_meeting_with_a_wall_uses_up_one_waypoint_however_far_it_is() {
    let (mut r, man) = at_wall(&[(21, 19)], (25, 15));
    r.fighters[man].path = [(24, 16), (23, 17), (22, 18), (21, 19)].map(|(x, y)| Pos::new(x, y)).to_vec();
    let left: Vec<usize> = (0..6)
        .map(|_| {
            r.step_one(man);
            r.fighters[man].path.len()
        })
        .collect();
    assert_eq!(left, [3, 3, 2, 2, 1, 1]);
}

/// State 6 calls neither `BattleMan_Step` nor `Melee_AdjacentEnemyDir` (`0x00483A88`): an enemy beside him who
/// has not struck is left alone. Ablation: the state-6 arm in `step_one` moved below `adjacent_enemy`.
#[test]
fn a_man_hitting_a_wall_does_not_turn_on_the_enemy_beside_him() {
    let (mut r, man) = at_wall(&[(20, 19)], (20, 15));
    hits(&mut r, man, 2);
    let enemy = 1 - man;
    place(&mut r, enemy, 19, 20);
    assert_eq!(hits(&mut r, man, 3), [1, 1, 1]);
    assert!(matches!(state(&r, man), State::AttackingWall(_)));
}

/// `:1588` `state = delayState`. Ablation: `resume.state()` to `State::Idle` in `batter`.
#[test]
fn a_man_goes_back_to_what_he_was_doing_when_the_wall_is_gone() {
    for was in [State::Idle, State::Chasing] {
        let (mut r, man) = at_wall(&[(20, 19)], (20, 15));
        let enemy = 1 - man;
        place(&mut r, enemy, 20, 10);
        let sim = r.fighters[man].sim;
        r.sim.figures[sim].state = was;
        hits(&mut r, man, 3);
        assert_eq!(state(&r, man), State::AttackingWall(Resume::from_state(was)));
        crate::siege::smash_walls(&mut r.field, 20, 20, 4);
        r.step_one(man);
        assert_eq!(state(&r, man), was);
    }
}

/// `BattleMen_SwapPlaces` (`0x0049005F`, `00490000.c:50`) answers 1 for a blocker in state 6, and
/// `local_10 = 3` sends his friend round. Ablation: `State::AttackingWall(_)` out of `swap_verdict`, and they swap.
#[test]
fn a_friend_does_not_pull_a_man_off_the_wall_he_is_hitting() {
    let mut r = BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 2)], &[(Troop::Pikemen, 1)]);
    r.siege.is_siege = true;
    let men: Vec<usize> = (0..r.fighters.len()).filter(|&i| r.fighters[i].troop == Troop::Swordsmen).collect();
    let (front, back) = (men[0], men[1]);
    assert_eq!(r.unit_of(front), r.unit_of(back));
    for i in [front, back] {
        r.fighters[i].side = SIDE_B;
        let sim = r.fighters[i].sim;
        r.sim.figures[sim].owner_is_human = true;
    }
    place(&mut r, front, 20, 20);
    place(&mut r, back, 20, 21);
    wall(&mut r, 20, 19);
    r.fighters[front].target = (20, 15);
    r.fighters[back].target = (20, 14);
    hits(&mut r, front, 2);
    r.step_one(back);
    assert_eq!((r.fighters[front].x, r.fighters[front].y), (20, 20), "he was swapped off the wall");
    assert_eq!((r.fighters[back].delay, r.fighters[back].reroutes), (0, 1), "his friend asks for a route");
}

/// A battle saved while a man hits a wall. Ablation: tags 9 to 11 of `state_of` answering `Resume::Idle`.
#[test]
fn a_save_keeps_the_man_at_his_wall_and_what_he_goes_back_to() {
    use l2_net::{Canonical, Decode, Encode, Reader};
    for resume in [Resume::Idle, Resume::Chasing, Resume::Shooting, Resume::FillingMoat] {
        let (mut r, man) = at_wall(&[(20, 19)], (20, 15));
        let sim = r.fighters[man].sim;
        r.sim.figures[sim].state = State::AttackingWall(resume);
        let mut out = Canonical::recording();
        r.encode(&mut out);
        let bytes = out.finish().bytes.unwrap();
        let back = BattleRunner::decode(&mut Reader::new(&bytes)).expect("our own bytes");
        assert_eq!(state(&back, man), State::AttackingWall(resume));
    }
}
