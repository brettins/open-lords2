//! C445, B381: `engagement::fight_out`, which has no counterpart in the original.

use l2_game::engagement::fight_out;
use l2_sim::castle::{self, CastleSheets};
use l2_sim::terrain::FieldSheets;
use l2_sim::{BattleRunner, Muster, Session, Troop, SIDE_A, SIDE_B};

type Troops<'a> = &'a [(Troop, u32)];

fn musters<'a>(att: Troops<'a>, def: Troops<'a>, player_attacks: bool) -> [Muster<'a>; 2] {
    [(att, 1, player_attacks), (def, 2, !player_attacks)]
        .map(|(troops, owner, human)| Muster { troops, owner, human, mercenaries: None })
}

/// `foot` is the besiegers' peasants and swordsmen.
fn siege(level: u8, seed: u64, foot: (u32, u32), player_attacks: bool) -> Option<BattleRunner> {
    let attackers = [(Troop::Peasants, foot.0), (Troop::Swordsmen, foot.1), (Troop::Archers, 70), (Troop::Catapults, 2), (Troop::BatteringRams, 2)];
    const GARRISON: Troops = &[(Troop::Archers, 70), (Troop::Swordsmen, 50)];
    let bytes = std::fs::read(l2_testkit::install_file(CastleSheets::FILE)?).ok()?;
    let sheets = CastleSheets::parse(&bytes)?;
    let sheet = sheets.get(level)?;
    let [a, d] = musters(&attackers, GARRISON, player_attacks);
    Some(BattleRunner::deploy_siege_on_sheet(castle::build(level, sheet), &castle::tables(sheet), seed, a, d, level))
}

/// 120 men behind a level-3 castle's broken gate: `Battle_AutoResolve`'s sum (`0x004AAD07`) has them hold.
/// Ablation: a fresh deployment of both armies at the head of `siege_out`.
#[test]
fn a_garrison_with_the_enemy_inside_fights_on_from_where_it_stands() {
    let mut lost = 0;
    for seed in 1000..1006u64 {
        let Some(mut r) = siege(2, seed, (110, 110), false) else { l2_testkit::skip!("no castle sheets") };
        while !r.siege.gate_breached && r.conclusion().is_none() && r.tick < 20_000 {
            r.step();
        }
        assert!(r.siege.gate_breached && r.conclusion().is_none(), "seed {seed}: the gate is down");
        let was = [SIDE_A, SIDE_B].map(|s| r.men_of_side(s));
        let end = fight_out(&mut r).expect("an end");
        let left = [SIDE_A, SIDE_B].map(|s| r.men_of_side(s));
        assert!(left[0] <= was[0] && left[1] <= was[1], "seed {seed}: the dead came back, {was:?} {left:?}");
        lost += (end.winner == SIDE_B) as u32;
    }
    assert!(lost >= 5, "{lost} of 6 lost");
}

/// A few besiegers left in the field: the garrison has to go out to them. Ablation: `gate_breached` in `siege_out` changed to `broke_in`.
#[test]
fn a_garrison_far_ahead_goes_out_to_the_last_of_them() {
    let (mut asked, mut ended) = (0, 0);
    // A seed picks one of a few battles, so the armies differ too. Only a battle still open with 26 besiegers or fewer is counted.
    for k in 0..24 {
        let Some(mut r) = siege(1, 1000 + k, (2 * k as u32, 20), false) else { l2_testkit::skip!("no castle sheets") };
        while r.men_of_side(SIDE_B) > 26 && r.conclusion().is_none() && r.tick < 20_000 {
            r.step();
        }
        if r.conclusion().is_none() && r.men_of_side(SIDE_B) <= 26 {
            asked += 1;
            ended += fight_out(&mut r).is_some() as u32;
        }
    }
    assert!(asked >= 3 && ended == asked, "{ended} of {asked} ended");
}

/// A player's engines and men need the siege orders to get in. Ablation: `set_commander(SIDE_B, false)` in `siege_out`.
#[test]
fn a_players_besiegers_are_led_over_the_walls() {
    let mut won = 0;
    for seed in 1000..1006u64 {
        let Some(mut r) = siege(1, seed, (110, 110), true) else { l2_testkit::skip!("no castle sheets") };
        r.run(500);
        won += fight_out(&mut r).is_some_and(|c| c.winner == SIDE_B) as u32;
    }
    assert!(won >= 4, "{won} of 6 won");
}

/// Equal armies in the open: about even, whichever side is the player's. The battlefields favour the attacker a little.
/// Ablation: the player's side told to go at the nearest enemy every 200 ticks, in place of `lead_both` (7 of 48 won).
#[test]
fn equal_armies_in_the_open_are_an_even_fight_for_the_player() {
    let Some(path) = l2_testkit::install_file(FieldSheets::FILE) else { l2_testkit::skip!("no fields") };
    let sheets = FieldSheets::parse(&std::fs::read(path).unwrap()).unwrap();
    let men: Troops = &[(Troop::Peasants, 300)];
    let (mut won, mut never) = (0, 0);
    for frame in (0..48).step_by(2) {
        for player_attacks in [true, false] {
            let [a, d] = musters(men, men, player_attacks);
            let seed = 77 + frame as u64;
            let field = l2_sim::terrain::build_field(sheets.get(frame).unwrap(), seed as u32);
            let mut r = BattleRunner::deploy_in_session(field, None, seed, a, d, None, Session::default());
            r.run(300);
            let end = fight_out(&mut r);
            never += end.is_none() as u32;
            won += end.is_some_and(|c| (c.winner == SIDE_B) == player_attacks) as u32;
        }
    }
    assert!((16..=32).contains(&won) && never == 0, "{won} of 48 won, {never} never ended");
}

/// Two armies who wait for each other. Ablation: `commit_both` and `point_at_nearest` in `field_out`.
#[test]
fn a_field_battle_ends_whoever_the_players_are() {
    let Some(path) = l2_testkit::install_file(FieldSheets::FILE) else { l2_testkit::skip!("no fields") };
    let sheets = FieldSheets::parse(&std::fs::read(path).unwrap()).unwrap();
    let peasants: Troops = &[(Troop::Peasants, 300)];
    let bows: Troops = &[(Troop::Archers, 100), (Troop::Crossbowmen, 60)];
    for (frame, men) in [(0, peasants), (17, peasants), (40, peasants), (23, bows), (25, bows), (36, bows), (47, bows)] {
        for humans in [[true, true], [true, false], [false, true]] {
            let [mut a, mut d] = musters(men, men, true);
            (a.human, d.human) = (humans[0], humans[1]);
            let seed = 77 + frame as u64;
            let field = l2_sim::terrain::build_field(sheets.get(frame).unwrap(), seed as u32);
            let mut r = BattleRunner::deploy_in_session(field, None, seed, a, d, None, Session::default());
            r.run(300);
            assert!(fight_out(&mut r).is_some(), "field {frame} {humans:?} never ended");
        }
    }
}
