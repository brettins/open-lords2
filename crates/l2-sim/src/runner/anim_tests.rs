//! Each of the four symptoms the player reported on 2026-09-14 has a test here
//! and an ablation beside it that fails without the fix.

use super::*;
use crate::terrain::Battlefield;
use super::blank_field;

const SEED: u64 = 0x5EED;

fn field() -> Battlefield {
    blank_field()
}

fn pair(a_troop: Troop, b_troop: Troop, gap: u8) -> BattleRunner {
    let mut r = BattleRunner::empty(field(), SEED);
    let a = r.sim.add(a_troop, SIDE_A, 4).unwrap();
    let b = r.sim.add(b_troop, SIDE_B, 4).unwrap();
    r.sim.figures[a].owner = 1;
    r.sim.figures[b].owner = 2;
    for (sim, x) in [(a, 20u8), (b, 20 + gap)] {
        r.fighters.push(Fighter {
            sim,
            troop: r.sim.figures[sim].troop,
            side: r.sim.figures[sim].side,
            x,
            y: 40,
            target: (x, 40),
            facing: 2,
            progress: Progress::default(),
            anim: Motion::Idle,
            phase: 0,
            facing_drawn: 2,
            fidget: 0,
            fidget_period: 0xB4,
            horse_frame: 0,
            path: Vec::new(),
            barred: 0,
            hold: 0,
            reroutes: 0,
            moat_cell: None,
            moat_load: 0,
            polar: 0,
            hand: 0,
            route_spent: false,
            just_ordered: false,
            corpse: 0,
            delay: 0,
            tg2: (0, 0),
        });
        r.occupant[40 * DIM + x as usize] = Some((r.fighters.len() - 1) as u16);
    }
    r.settle();
    r
}

#[test]
fn a_man_whose_opponent_dies_stops_striking_within_ten_ticks() {
    let mut r = pair(Troop::Swordsmen, Troop::Swordsmen, 1);
    let mine = r.fighters[0].sim;
    r.sim.figures[mine].state = crate::State::Chasing;
    for _ in 0..40 {
        r.run(1);
        if r.fighters[0].anim == Motion::Attacking {
            break;
        }
    }
    assert_eq!(r.fighters[0].anim, Motion::Attacking, "they never engaged");

    let victim = r.fighters[1].sim;
    r.sim.figures[victim].men = 0;
    r.sim.figures[victim].state = crate::State::Dead;
    for _ in 0..10 {
        r.run(1);
        if r.fighters[0].anim != Motion::Attacking {
            break;
        }
    }
    assert_ne!(r.fighters[0].anim, Motion::Attacking, "still hacking at a corpse");
    assert_eq!(r.fighters[0].anim, Motion::Idle);
}

#[test]
fn an_archer_enters_shooting_before_the_arrow_is_loosed() {
    let mut r = pair(Troop::Archers, Troop::Peasants, 10);
    let mut drew_at = None;
    let mut loosed_at = None;
    for t in 0..200 {
        r.run(1);
        if drew_at.is_none() && r.fighters[0].anim == Motion::Shooting {
            drew_at = Some(t);
        }
        if loosed_at.is_none() && r.missiles.iter().next().is_some() {
            loosed_at = Some(t);
        }
    }
    let drew = drew_at.expect("the archer never drew his bow");
    let loosed = loosed_at.expect("the archer never shot");
    let window = loosed - drew;
    assert!(drew < loosed, "drew at {drew}, loosed at {loosed}");
    assert!(
        (1..=crate::missile::ACQUIRE_LEAD as i32 + 1).contains(&window),
        "the draw is the acquisition window, not {window} ticks"
    );
}

/// **The draw is held for the whole reload.** `BattleMan_FireMissile`
/// (`0x00483337`) calls `Anim_DrawBow` at its tail on every tick the figure has
/// a target, and `swingTimer` — [`crate::Figure::reload_counter`] — steps once
/// a tick under it, so `l2_view::drawbow`'s curve walks the three poses.
#[test]
fn the_bow_stays_drawn_across_the_reload_and_the_swing_timer_walks_the_curve() {
    let mut r = pair(Troop::Archers, Troop::Peasants, 10);
    let sim = r.fighters[0].sim;
    let (mut held, mut swings) = (0u32, std::collections::BTreeSet::new());
    for _ in 0..200 {
        r.run(1);
        if r.fighters[0].anim == Motion::Shooting {
            held += 1;
            swings.insert(r.sim.figures[sim].reload_counter.min(0x4F));
        }
    }
    assert!(held > 30, "the bow was up for {held} ticks of 200");
    let (lo, hi) = (*swings.iter().next().unwrap(), *swings.iter().last().unwrap());
    assert!(hi - lo >= 24, "swingTimer only covered {lo}…{hi}");
}

/// **The fidget belongs to `Anim_StandA2` alone** (`0x004872AE`): it is the one
/// function that writes `+0x0B`, and it does not reset it on arrival.
#[test]
fn only_standing_touches_the_fidget_counter() {
    let mut r = pair(Troop::Swordsmen, Troop::Swordsmen, 12);
    r.fighters[0].fidget = 100;
    r.fighters[0].facing_drawn = 5;
    r.march(0, true);
    assert_eq!(r.fighters[0].fidget, 100, "marching reset the counter");
    r.strike(0, 3);
    assert_eq!(r.fighters[0].fidget, 100, "striking reset the counter");
    r.shoot(0);
    assert_eq!(r.fighters[0].fidget, 100, "drawing reset the counter");
    r.fighters[0].facing_drawn = 5;
    r.stand(0);
    assert_eq!(r.fighters[0].fidget, 101);
    assert_eq!(r.fighters[0].facing_drawn, 5, "standing rewrote the drawn facing");
}

#[test]
fn no_figure_alternates_pose_tick_by_tick() {
    let mut r = pair(Troop::Swordsmen, Troop::Pikemen, 12);
    let n = r.fighters.len();
    let mut last: Vec<Motion> = r.fighters.iter().map(|f| f.anim).collect();
    let mut flips = vec![0u32; n];
    let mut changed_last_tick = vec![false; n];
    for _ in 0..600 {
        r.run(1);
        for i in 0..n {
            let now = r.fighters[i].anim;
            let changed = now != last[i];
            if changed && changed_last_tick[i] {
                flips[i] += 1;
            }
            changed_last_tick[i] = changed;
            last[i] = now;
        }
    }
    let worst = flips.iter().max().copied().unwrap_or(0);
    assert!(worst <= 2, "a figure changed pose on consecutive ticks {worst} times");
}

#[test]
fn a_man_on_his_destination_never_marches() {
    let mut r = pair(Troop::Peasants, Troop::Peasants, 30);
    for _ in 0..120 {
        r.run(1);
        assert_ne!(
            r.fighters[0].anim,
            Motion::Walking,
            "a man who has arrived marched on the spot"
        );
    }
}

/// **A barred man stands where he wanted to go.** `BattleMan_StateWalk`
/// (`0x0048314E`, `00480000.c:1359`) runs `Anim_Walk` before it knows the step
/// was refused, so `facingDrawn` and the walk phase have already moved;
/// `Anim_StandA2` only takes the frame back.
#[test]
fn a_refused_step_still_turns_the_drawn_facing() {
    let mut r = pair(Troop::Peasants, Troop::Peasants, 30);
    r.fighters[0].facing_drawn = 7;
    r.fighters[0].facing = 3;
    r.fighters[0].phase = 0;
    r.march(0, false);
    assert_eq!(r.fighters[0].anim, Motion::Idle, "a refused step stands");
    assert_eq!(r.fighters[0].facing_drawn, 3, "Anim_Walk wrote the facing first");
    assert_eq!(r.fighters[0].phase, 1, "and stepped the walk phase");
}

/// **Only the swinging man's phase moves** — `Anim_StrikeA2`'s `animPhase + 1`
/// sits inside `if (role == 1)` (`00480000.c:2509`), and `Anim_StandA2` and
/// `Anim_DrawBowA2` never touch it.
#[test]
fn the_defenders_strike_phase_is_frozen_and_a_stander_never_steps_it() {
    let mut r = pair(Troop::Swordsmen, Troop::Swordsmen, 1);
    let (a, b) = (r.fighters[0].sim, r.fighters[1].sim);
    r.sim.figures[a].role = crate::Role::Attacking;
    r.sim.figures[b].role = crate::Role::Defending;
    r.fighters[0].phase = 4;
    r.fighters[1].phase = 4;
    for _ in 0..6 {
        r.strike(0, 2);
        r.strike(1, 6);
    }
    assert_eq!(r.fighters[0].phase, 10, "the attacker swings");
    assert_eq!(r.fighters[1].phase, 4, "the defender's cycle is frozen");
    r.fighters[0].phase = 7;
    for _ in 0..6 {
        r.stand(0);
        r.shoot(0);
    }
    assert_eq!(r.fighters[0].phase, 7, "standing and drawing leave it alone");
}

/// **A wall-batterer swings.** `BattleMan_StateAttackWall` (`0x00483A88`) sets
/// `role = 1` on the line before `Anim_Strike` (`00480000.c:1556`).
#[test]
fn a_man_hitting_a_wall_takes_the_attacking_role() {
    let mut r = pair(Troop::Swordsmen, Troop::Swordsmen, 30);
    let sim = r.fighters[1].sim;
    r.sim.figures[sim].role = crate::Role::Defending;
    let (x, y) = (r.fighters[1].x, r.fighters[1].y);
    let dst = y as usize * DIM + (x as usize + 1);
    r.field.cells[dst].flags |= crate::siege::FLAG_WALL;
    r.field.cells[y as usize * DIM + x as usize].surface = crate::siege::SURFACE_BAILEY;
    assert!(r.strike_castle(1, dst), "the wall arm did not run");
    assert_eq!(r.fighters[1].anim, Motion::Walking, "state 6 swings from the next frame, 00480000.c:6438");
    r.step_one(1);
    assert_eq!(r.sim.figures[sim].role, crate::Role::Attacking);
    assert_eq!(r.fighters[1].anim, Motion::Attacking);
}

/// **No engine runs a man's cycle.** `Anim_StrikeA2` (`00480000.c:2477`) and
/// `Anim_WalkA2` (`2773`) gate on `troopType < 7`; over 7 they call
/// `FUN_00488793` / `FUN_00488436`, which write no `facingDrawn` and step
/// `animPhase` for the oil pot alone, in both (`3364`, `3327`) — `+= 1`
/// **clamped** at 0x2F, not `% 48`, and the seed `(index * 9 + x * 16) & 0x3F`
/// reaches 63. A ram's counter moves in state 14 alone, below.
#[test]
fn a_siege_engine_keeps_its_counter_out_of_the_walk_and_strike_arms() {
    let mut r = pair(Troop::BatteringRams, Troop::Oil, 4);
    for i in [0, 1] {
        r.fighters[i].phase = 7;
        r.fighters[i].facing_drawn = 2;
    }
    r.strike(0, 5);
    r.march(1, true);
    assert_eq!((r.fighters[0].anim, r.fighters[0].phase), (Motion::Attacking, 7));
    assert_eq!((r.fighters[1].anim, r.fighters[1].phase), (Motion::Walking, 8), "the pot bubbles while it walks");
    assert_eq!((r.fighters[0].facing_drawn, r.fighters[1].facing_drawn), (2, 2));
    r.fighters[1].phase = 63;
    r.stand(1);
    assert_eq!(r.fighters[1].phase, 0, "0x2F is a clamp, not a wrap");
    r.stand(1);
    assert_eq!(r.fighters[1].phase, 1);
}

/// `FUN_0048895E` (`00480000.c:3429-3431`): troop 9 alone, `animPhase - 1`, and the
/// unsigned `0x8F < animPhase` catches both the wrap past zero and a seed above it.
#[test]
fn the_engine_at_work_counts_a_ram_down_and_no_other_engine() {
    let mut r = pair(Troop::BatteringRams, Troop::Catapults, 4);
    r.fighters[0].phase = 1;
    r.fighters[1].phase = 7;
    r.engine_work(0);
    r.engine_work(1);
    assert_eq!((r.fighters[0].anim, r.fighters[0].phase), (Motion::Attacking, 0));
    assert_eq!(r.fighters[1].phase, 7, "a catapult's arm is `reload_counter`");
    r.engine_work(0);
    assert_eq!(r.fighters[0].phase, RAM_BEAM_TOP, "past zero");
    r.fighters[0].phase = 0xC8;
    r.engine_work(0);
    assert_eq!(r.fighters[0].phase, RAM_BEAM_TOP, "a seed above the ceiling");
}
