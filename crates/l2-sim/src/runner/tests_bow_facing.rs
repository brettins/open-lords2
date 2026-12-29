//! #60: `BattleMan_FireMissile` turns the man to his target as it picks it, by `Dir_FromDeltaOctant`.

use crate::runner::*;
use crate::Troop;

fn archer_and_peasant(shooter: Troop, at: (u8, u8)) -> (BattleRunner, usize, usize) {
    let mut r = BattleRunner::deploy_armies(
        blank_field(),
        DEFAULT_SEED,
        Army { troops: &[(Troop::Peasants, 1)], owner: 2, human: true },
        Army { troops: &[(shooter, 1)], owner: 1, human: true },
    );
    let s = r.fighters.iter().position(|f| f.troop == shooter).expect("the shooter");
    let t = r.fighters.iter().position(|f| f.troop == Troop::Peasants).expect("the peasant");
    for (i, (x, y)) in [(s, (40u8, 40u8)), (t, at)] {
        crate::runner::movement::place(&mut r, i, x, y);
        r.fighters[i].target = (x, y);
        r.fighters[i].progress = Progress::default();
    }
    r.fighters[s].facing = 6;
    r.settle();
    (r, s, t)
}

/// Ablation, run: delete the `facing` write in `reload_tick`'s acquisition arm; he keeps facing west and the bow is drawn west.
#[test]
fn an_idle_archer_turns_to_the_man_he_picks_and_draws_the_bow_that_way() {
    for shooter in [Troop::Archers, Troop::Crossbowmen] {
        let (mut r, s, _) = archer_and_peasant(shooter, (45, 42));
        let sim = r.fighters[s].sim;
        for _ in 0..400 {
            r.step();
            if r.sim.figures[sim].firing > 0 {
                break;
            }
        }
        assert!(r.sim.figures[sim].firing > 0, "{shooter:?} loosed");
        assert_eq!(r.fighters[s].facing, 3, "{shooter:?}: five east, two south is the south-east octant");
        assert_eq!(r.fighters[s].facing_drawn, 3, "{shooter:?}: and the bow is drawn that way");
    }
}

/// Ablation, run: `closing.rs`'s `facing_octant` back to `facing_from_delta`; a bow sent onto a man five east and two south faces east.
#[test]
fn a_bow_sent_onto_a_man_faces_him_by_the_three_to_one_cone() {
    let (mut r, s, _) = archer_and_peasant(Troop::Archers, (45, 42));
    let unit = r.unit_of(s);
    r.order_unit(unit, 45, 42);
    r.reform_unit(unit);
    assert_eq!(r.sim.figures[r.fighters[s].sim].state, State::Shooting);
    r.step();
    assert_eq!(r.fighters[s].facing, 3);
    assert_eq!(r.fighters[s].facing_drawn, 3);
}

/// `Missile_FindTarget` (`0x004956CC`) skips `state == 2`: a body still holding its owner is no target. Ablation: that test out of `best_target`.
#[test]
fn a_bow_does_not_pick_a_body() {
    let (mut r, s, t) = archer_and_peasant(Troop::Archers, (45, 42));
    let dead = r.fighters[t].sim;
    assert_eq!(r.missile_target(s, 15), Some(dead));
    r.sim.figures[dead].state = State::Dead;
    assert_ne!(r.sim.figures[dead].owner, 0);
    assert_eq!(r.missile_target(s, 15), None);
}
