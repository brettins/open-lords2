use super::missiles::firing_line;
use super::super::*;

/// Set the cells `xs` of the firing row to `flags` and `elevation`, and keep
/// the mover's map in step with them.
fn paint(r: &mut BattleRunner, xs: std::ops::RangeInclusive<usize>, flags: u8, elevation: u8) {
    for x in xs {
        let c = 40 * DIM + x;
        r.field.cells[c].flags |= flags;
        r.field.cells[c].elevation = elevation;
        r.sync_cell(c);
    }
}

#[test]
fn an_arrow_flies_over_a_river() {
    let mut r = firing_line(Troop::Archers, Troop::Peasants, 10);
    paint(&mut r, 23..=27, crate::terrain::flag::IMPASSABLE, 0);
    r.run(600);
    assert!(r.men_of_side(SIDE_B) < 4, "water stops a man, not an arrow");
}

#[test]
fn an_archer_on_a_wall_shoots_over_the_parapet() {
    let mut r = firing_line(Troop::Archers, Troop::Peasants, 10);
    paint(&mut r, 20..=20, 0, 1);
    paint(&mut r, 21..=22, crate::terrain::flag::IMPASSABLE | crate::siege::FLAG_WALL, 1);
    paint(&mut r, 24..=25, crate::terrain::flag::IMPASSABLE, 0);
    r.run(600);
    assert!(r.men_of_side(SIDE_B) < 4, "the parapet and the moat let the arrow pass");
}

#[test]
fn an_archer_on_the_ground_hits_a_man_on_the_wall() {
    let mut r = firing_line(Troop::Archers, Troop::Peasants, 10);
    paint(&mut r, 24..=25, crate::terrain::flag::IMPASSABLE, 0);
    paint(&mut r, 28..=29, crate::terrain::flag::IMPASSABLE | crate::siege::FLAG_WALL, 1);
    paint(&mut r, 30..=30, 0, 1);
    r.run(600);
    assert!(r.men_of_side(SIDE_B) < 4, "the moat and the wall face let the arrow pass");
}

/// Missile_Step 0x00492C8B 00490000.c:1242 `local_2c = 99` on a `0x80` cell, so :1253 keeps a
/// shot at launch elevation in the air; :1247 `blockedTicks > 0x20` frees it. Ablation: `freed_at`.
#[test]
fn a_hill_frees_an_arrow_only_when_its_counter_runs_out() {
    let mut r = firing_line(Troop::Archers, Troop::Peasants, 10);
    paint(&mut r, 24..=24, crate::terrain::flag::BLOCKED, 0);
    let slot = crate::missile::spawn(&mut r.missiles, 1, WeaponClass::Bow, 0, (20, 40), (24, 40), 50, 0).unwrap();
    let m = r.missiles.get_mut(slot);
    (m.cell_x, m.cell_y) = (24, 40);
    let mut flown = 0;
    while r.missile_blocked_tests(slot) {
        flown += 1;
    }
    assert_eq!(flown, 0x20 - 4, "the counter is seeded 4 for shooter 0, and frees past 0x20");
}

fn arrow_at(r: &mut BattleRunner, at: (u8, u8), to: (u8, u8)) -> usize {
    let slot = crate::missile::spawn(&mut r.missiles, 1, WeaponClass::Bow, 0, (20, 40), to, 50, 0).unwrap();
    let m = r.missiles.get_mut(slot);
    (m.cell_x, m.cell_y) = (at.0.into(), at.1.into());
    slot
}

/// Missile_Step 0x00492C8B 00490000.c:1247 counts once a frame, before the sub-step loop (:1269).
/// Ablation: the blocked tests back inside the loop count four.
#[test]
fn a_blocked_arrow_counts_frames_not_sub_steps() {
    let mut r = firing_line(Troop::Archers, Troop::Peasants, 10);
    paint(&mut r, 24..=24, crate::terrain::flag::BLOCKED, 0);
    let slot = arrow_at(&mut r, (24, 40), (24, 40));
    let before = r.missiles.get(slot).blocked_ticks;
    assert!(r.step_missile(slot));
    assert_eq!(r.missiles.get(slot).blocked_ticks, before + 1);
}

/// Missile_Step 0x00492C8B 00490000.c:1237-1258 read the cell the frame starts in, so an arrow
/// that flies onto a spent counter's `0x80` cell stops a frame later. Ablation: the tests in the loop.
#[test]
fn an_arrow_entering_a_blocked_cell_stops_the_next_frame() {
    let mut r = firing_line(Troop::Archers, Troop::Peasants, 10);
    paint(&mut r, 21..=30, crate::terrain::flag::BLOCKED, 0);
    let slot = arrow_at(&mut r, (20, 40), (30, 40));
    r.missiles.get_mut(slot).blocked_ticks = crate::missile::BLOCKED_LIMIT;
    let mut frames = 0;
    while r.missiles.get(slot).cell_x == 20 {
        assert!(r.step_missile(slot), "the frame began on open ground");
        frames += 1;
        assert!(frames < 64, "the arrow never left its cell");
    }
    assert!(!r.step_missile(slot), "and the next one begins on the hill");
}

/// Missile_Step 0x00492C8B 00490000.c:1240 has no `+0x3C` gate: a spent arrow is still stopped.
/// Ablation: `if ttl != 0 { return true }` at the top of `missile_blocked_tests`.
#[test]
fn a_spent_arrow_is_still_stopped() {
    let mut r = firing_line(Troop::Archers, Troop::Peasants, 10);
    paint(&mut r, 24..=24, crate::terrain::flag::BLOCKED, 0);
    let slot = arrow_at(&mut r, (24, 40), (24, 40));
    let m = r.missiles.get_mut(slot);
    (m.ttl, m.blocked_ticks) = (5, crate::missile::BLOCKED_LIMIT);
    assert!(!r.missile_blocked_tests(slot));
    assert!(!r.missiles.get(slot).is_live());
}

/// Missile_Step 0x00492C8B caps a hit on an engine at `2 * (g_battleSizeClass * 5 + 5)` (`+ 10` for a human's). C404
/// Ablation: `let class = 0` in `step_missile`.
#[test]
fn a_bigger_battles_arrow_may_hurt_a_ram_more() {
    for (class, hits) in [(0, 10), (3, 40)] {
        let mut r = firing_line(Troop::BatteringRams, Troop::Archers, 10);
        r.size_class = class;
        let ram = r.fighters.iter().position(|f| f.troop == Troop::BatteringRams).unwrap();
        let (at, sim) = ((r.fighters[ram].x, r.fighters[ram].y), r.fighters[ram].sim);
        r.sim.figures[sim].owner_is_human = false;
        r.occupant[usize::from(at.1) * DIM + usize::from(at.0)] = Some(ram as u16);
        let slot = crate::missile::spawn(&mut r.missiles, 2, WeaponClass::Bow, 0, (at.0 - 2, at.1), at, 900, 0).unwrap();
        while r.missiles.get(slot).ttl == 0 {
            assert!(r.step_missile(slot));
        }
        assert_eq!(r.sim.figures[sim].hits, hits, "class {class}");
    }
}
