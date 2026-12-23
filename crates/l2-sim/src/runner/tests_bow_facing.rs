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
        let old = r.fighters[i].y as usize * DIM + r.fighters[i].x as usize;
        if r.occupant[old] == Some(i as u16) {
            r.occupant[old] = None;
        }
        let f = &mut r.fighters[i];
        (f.x, f.y, f.target) = (x, y, (x, y));
        f.path.clear();
        f.progress = Progress::default();
        r.occupant[y as usize * DIM + x as usize] = Some(i as u16);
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
    assert_eq!(r.sim.figures[r.fighters[s].sim].state, State::Shooting);
    r.step();
    assert_eq!(r.fighters[s].facing, 3);
    assert_eq!(r.fighters[s].facing_drawn, 3);
}
