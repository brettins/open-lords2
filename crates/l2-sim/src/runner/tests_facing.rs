//! #208: `BattleMan_Step` writes `dirc` only where the step succeeds, and `BattleMan_StateDelay` runs `Anim_Stand`.

use crate::runner::*;
use crate::Troop;

fn two_of_a_unit() -> (BattleRunner, usize, usize) {
    let mut r =
        BattleRunner::deploy(blank_field(), &[(Troop::Swordsmen, 2)], &[(Troop::Pikemen, 1)]);
    let two: Vec<usize> =
        (0..r.fighters.len()).filter(|&i| r.fighters[i].troop == Troop::Swordsmen).collect();
    let (a, b) = (two[0], two[1]);
    for (i, x, y) in [(a, 10u8, 10u8), (b, 10, 9)] {
        let old = r.fighters[i].y as usize * DIM + r.fighters[i].x as usize;
        if r.occupant[old] == Some(i as u16) {
            r.occupant[old] = None;
        }
        let f = &mut r.fighters[i];
        (f.x, f.y, f.hold, f.barred, f.delay) = (x, y, 0, 0, 0);
        f.path.clear();
        r.occupant[y as usize * DIM + x as usize] = Some(i as u16);
    }
    (r, a, b)
}

/// North of `a`, and a facing that is not north.
fn north_and_other() -> (u8, u8) {
    let north = facing_from_delta(0, -1).expect("a facing");
    (north, (north + 3) % 8)
}

/// Ablation, run: delete the `facing = before` restore in `step_one`; the refused man turns to the cell he was refused.
#[test]
fn a_refused_step_leaves_the_man_facing_as_he_was() {
    let (mut r, a, b) = two_of_a_unit();
    let (north, other) = north_and_other();
    let sim = r.fighters[b].sim;
    r.sim.figures[sim].state = State::Chasing;
    r.sim.figures[sim].owner_is_human = true;
    r.fighters[a].target = (10, 9);
    r.fighters[a].facing = other;
    r.step_one(a);
    assert_eq!(r.fighters[a].delay, (b & 1) as u8 + 1, "the comrade was refused, and he waits");
    assert_eq!(r.fighters[a].facing, other, "the refusal wrote no direction, not {north}");
}

/// The step that is made still writes `dirc` (`00480000.c:6585`).
#[test]
fn a_made_step_turns_the_man() {
    let (mut r, a, b) = two_of_a_unit();
    let (north, other) = north_and_other();
    let old = r.fighters[b].y as usize * DIM + r.fighters[b].x as usize;
    r.occupant[old] = None;
    r.fighters[b].x = 30;
    r.fighters[a].target = (10, 9);
    r.fighters[a].facing = other;
    r.step_one(a);
    assert_eq!((r.fighters[a].x, r.fighters[a].y), (10, 9), "he stepped");
    assert_eq!(r.fighters[a].facing, north);
}

/// Ablation, run: `self.stand(i)` in `step_one`'s delay arm back to `anim = Motion::Idle`; the fidget stands still.
#[test]
fn a_waiting_mans_fidget_counter_runs() {
    let (mut r, a, _) = two_of_a_unit();
    r.fighters[a].delay = 2;
    r.fighters[a].fidget = 0;
    r.step_one(a);
    assert_eq!(r.fighters[a].fidget, 1, "`Anim_Stand` stepped it on the first frame of the wait");
    r.step_one(a);
    assert_eq!(r.fighters[a].fidget, 2);
}
