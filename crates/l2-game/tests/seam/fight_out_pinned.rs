//! C445: `engagement::fight_out` gives the same bytes on every platform. No game files, so CI runs it on Windows, macOS and Linux.

use l2_game::engagement::fight_out;
use l2_net::{xxhash64, Canonical};
use l2_sim::{siege, BattleRunner, Muster, Session, Troop};

const MIXED: &[(Troop, u32)] = &[(Troop::Peasants, 80), (Troop::Archers, 60), (Troop::Swordsmen, 60), (Troop::Knights, 20)];
const STORM: &[(Troop, u32)] = &[(Troop::Peasants, 110), (Troop::Swordsmen, 110), (Troop::Archers, 70), (Troop::Catapults, 2), (Troop::BatteringRams, 2)];
const GARRISON: &[(Troop, u32)] = &[(Troop::Archers, 70), (Troop::Swordsmen, 50)];

/// The hash of the whole battle after Autocalc at tick 300.
fn ended(mut r: BattleRunner) -> (u32, u64) {
    r.run(300);
    fight_out(&mut r);
    (r.tick, xxhash64(&Canonical::bytes_of(&r), 0))
}

/// A change to the battle's rules moves these: run the test and copy the left side, once, on any machine.
/// Ablation: one tick more in `ended`.
#[test]
fn autocalc_ends_a_battle_in_the_same_bytes_on_every_platform() {
    let m = |troops, owner, human| Muster { troops, owner, human, mercenaries: None };
    let mut got = vec![];
    for player_attacks in [true, false] {
        let field = l2_sim::runner::blank_field();
        let (a, d) = (m(MIXED, 1, player_attacks), m(MIXED, 2, !player_attacks));
        got.push(ended(BattleRunner::deploy_in_session(field, None, 77, a, d, None, Session::default())));
        let (a, d) = (m(STORM, 1, player_attacks), m(GARRISON, 2, !player_attacks));
        got.push(ended(BattleRunner::deploy_siege(siege::our_castle(4), 96, a, d, 4)));
    }
    let want: [(u32, u64); 4] = [(4112, 2207464814478955126), (6282, 13854026840585311593), (5066, 1349423796402512536), (4370, 1111729790968198059)];
    assert_eq!(got, want);
}
