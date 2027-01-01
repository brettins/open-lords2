//! C445, ours: the computer leading both sides of a field, `BattleRunner::lead_both`.

use super::modern_tests::*;
use super::*;

const MEN: &[(Troop, u16)] = &[(Troop::Swordsmen, 30)];

/// `Battle_UpdateStrengthAdvantage` (`0x0047FC01`) reads about 0 for each of two equal armies: its jitter is -10 to 21.
/// Ablations: `self.owner.map_or` in `Ai::leads` answering `!human`; `Some(s) if s.leads` in `update_all_units`.
#[test]
fn each_side_weighs_its_own_men_against_the_others() {
    let mut r = duel(MEN, MEN);
    r.lead_both(SIDE_A);
    r.run(120);
    let second = r.second_ai.as_ref().expect("a second set");
    for ai in [&r.ai, second] {
        assert!((-10..=21).contains(&ai.strength_advantage), "{}", ai.strength_advantage);
        assert!(ai.men_total > 0);
    }
    let mut thought = [0; 2];
    for _ in 0..600 {
        r.step();
        let second = r.second_ai.as_ref().unwrap();
        for u in r.units.live() {
            let mine = r.units.get(u).side == SIDE_A;
            thought[0] += (mine && r.ai.last_action[u] != crate::ai::Action::NoThink) as u32;
            thought[1] += (!mine && second.last_action[u] != crate::ai::Action::NoThink) as u32;
        }
    }
    assert!(thought.iter().all(|&t| t > 0), "{thought:?}");
}

/// A queued order is the old commander's. Ablation: `self.modern.modes[u] = Default::default()` in `set_commander`.
#[test]
fn a_new_commander_drops_the_queued_orders() {
    for human in [true, false] {
        let mut r = duel(MEN, MEN);
        let mine = unit_of_troop(&r, Troop::Swordsmen);
        let side = r.units.get(mine).side;
        for x in [40, 50] {
            r.command(ME, &men(&r, &[mine]), Verb::Move, (x, 40), None, true);
        }
        assert!(!r.modern.mode(mine).queue.is_empty());
        r.set_commander(side, human);
        assert!(r.modern.mode(mine).queue.is_empty(), "{human}");
    }
}
