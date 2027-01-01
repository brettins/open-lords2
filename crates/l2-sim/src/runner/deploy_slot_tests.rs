//! B8: `Deploy_SlotForUnit` (`0x0048169E`) and a side's thirteenth unit.

use super::*;
use l2_net::{Quirk, Quirks};

fn field_of(quirks: Quirks) -> BattleRunner {
    let few = [(Troop::Peasants, 40)];
    let all = [Troop::Knights, Troop::Swordsmen, Troop::Macemen, Troop::Pikemen, Troop::Crossbowmen, Troop::Archers, Troop::Peasants];
    let many = all.map(|t| (t, if t == Troop::Knights { 620 } else { 90 }));
    let m = |troops, owner| Muster { troops, owner, human: true, mercenaries: None };
    let session = Session { quirks, ..Session::default() };
    BattleRunner::deploy_in_session(blank_field(), None, 7, m(&few, 1), m(&many, 2), None, session)
}

/// A defending army of 620 knights and 90 of each other man makes more than twelve units: no oil needed.
/// Ablation: `ordinal % 12` in `deploy_slot`; `runner.ai.quirks = session.quirks` in `deploy_prepared`.
#[test]
fn a_defenders_thirteenth_unit_starts_with_its_own_side_when_fixed() {
    let mut fixed = Quirks::FAITHFUL;
    fixed.set_reproduced(Quirk::ThirteenthUnitDeploysWithEnemy, false);
    for (quirks, strays) in [(Quirks::FAITHFUL, true), (fixed, false)] {
        let r = field_of(quirks);
        let units = r.units.live().filter(|&u| r.units.get(u).side == SIDE_A).count();
        assert!(units > 12, "{units} units");
        let (own, enemy) = (r.home(SIDE_A), r.home(SIDE_B));
        let far = |f: &&Fighter| f.side == SIDE_A && f.y.abs_diff(own.1) > f.y.abs_diff(enemy.1);
        assert_eq!(r.fighters.iter().any(|f| far(&f)), strays, "own end {own:?}, the enemy's {enemy:?}");
    }
}
