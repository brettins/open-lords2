//! C453, B381: a siege given up from either side (`Battle_RetreatButton` 0x0043BA29 names the garrison's *Surrender*).

use super::*;
use l2_net::Quirk;
use l2_sim::{SIDE_A, SIDE_B};

fn given_up(side: l2_sim::Side, kept: bool, besiegers: i32) -> (Kingdom, usize, usize, BattleReport) {
    let (mut k, a, d) = siege_kingdom(2, [1, 0, 0]);
    k.options.quirks.set_reproduced(Quirk::GivingUpIgnoresTheBattle, kept);
    let u = k.campaign.units.get_mut(a).unwrap();
    u.troops = [0; TROOP_TYPES];
    u.troops[TroopType::Peasant.index()] = besiegers;
    u.men = besiegers;
    let mut runner = begin_fight(&mut k, a, d, Some(1), 0x5A11).expect("a siege");
    runner.withdraw(side);
    let report = resolve_fought(&mut k, a, d, 3, Some(1), 0, runner).expect("a report");
    (k, a, d, report)
}

/// Ablation: `&& !(castle_level.is_some() && verdict.attacker_won)` in `resolve_battle`: 75 of the 150 get away.
#[test]
fn a_surrendered_castle_falls_with_its_whole_garrison() {
    let (k, a, d, r) = given_up(SIDE_A, false, 350);
    assert!(r.verdict.attacker_won && r.aftermath.loser_destroyed);
    assert_eq!((k.counties[3].owner, k.counties[3].garrison_unit()), (1, 0));
    assert!(k.campaign.units.get(d).is_none());
    assert_eq!((r.attacker_men, r.defender_men), ((350, 350), (150, 0)));
    assert_eq!(k.campaign.units.get(a).unwrap().besieging_county, 0);
}

/// Ablations: `u.besieging_county = 0` in `resolve_battle`; `is_fixed` there.
#[test]
fn a_besieger_who_retreats_needs_fifty_left() {
    for (kept, men, left) in [(false, 100, Some(50)), (false, 98, None), (true, 98, Some(49))] {
        let (k, a, d, r) = given_up(SIDE_B, kept, men);
        assert!(!r.verdict.attacker_won);
        assert_eq!(k.campaign.units.get(a).map(|u| (u.men, u.besieging_county)), left.map(|m| (m, 0)), "{kept} {men}");
        assert_eq!(r.attacker_men, (men, left.unwrap_or(0)));
        assert_eq!((k.counties[3].owner, k.counties[3].garrison_unit()), (2, d), "the castle holds");
        assert_eq!(k.campaign.units.get(d).unwrap().besieged_by, 0);
    }
}
