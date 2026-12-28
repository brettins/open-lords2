#![allow(unused_imports)]
use super::*;
use super::handlers::*;
use super::breaches_and_assaults::*;
use super::wall_damage::*;
use super::player_tactics::*;
use l2_sim::ai::{handler_for, TABLE_FIELD, TABLE_SIEGE_ATT, TABLE_SIEGE_DEF};
use l2_sim::runner::{ASSAULT_REPEATS_BELOW_LEVEL, ASSAULT_REPEAT_SCORE};
use l2_sim::siege::{
    self, SiegeState, FLAG_KEEP, FLAG_WALL, SURFACE_BAILEY, SURFACE_RAMPART_WALK, SURFACE_WALL,
};
use l2_sim::{BattleRunner, End, Muster, Troop, SIDE_A, SIDE_B};

/// | | |
/// |---|---|
/// | a breach was **one cell wide** | `Wall_Smash` (`FUN_0049694F`) opens a 9 × 9 |
/// | the approach score started at **0** | `Battlefield_BuildCastle` writes 500, and 0 only when there is a ditch |
/// | the wall stood at **elevation 2** | the builder's structure code 8 writes 1, and a step of 2 cannot be climbed |
/// | the rampart walk sat **against the wall** | `Wall_Collapse` scores only bailey neighbours, so a catapult earned nothing |
#[test]
fn a_besieger_with_eight_hundred_men_takes_a_castle_held_by_two() {
    // `Missile_Step`'s counting arm against a wall plays `FUN_004262CF(0xF)`,
    // `cathit.wav`, so a listener must be told each time a catapult's shot is
    // counted. Summed over the five levels because which way in a level takes
    // differs. Ablation: delete `self.sim.cues.wall_struck()` in
    // `BattleRunner::strike_wall_with_shot`.
    let mut walls_struck = 0;
    for level in 0..=4u8 {
        let mut r = storming_party(level);
        assert_eq!(r.men_of_side(SIDE_B), 848, "the besieger, level {level}");
        assert!(r.living(SIDE_A) <= 2, "a garrison of at most two figures");

        let mut ticks = 0;
        let mut got_inside = 0;
        let end = loop {
            r.run(500);
            ticks += 500;
            got_inside = got_inside.max(r.ai.attackers_on_wall);
            if let Some(c) = r.conclusion() {
                break c;
            }
            assert!(
                ticks < 200_000,
                "level {level}: 848 men still outside after {ticks} frames — \
                 approach {} breach {} gate {} ramparts {} engines {} inside {got_inside}",
                r.ai.approach_score,
                r.ai.breach_score,
                r.siege.gate_breached,
                r.siege.ramparts_breached,
                r.ai.siege_engine_count,
            );
        };
        assert_eq!(end.winner, SIDE_B, "level {level}: the besieger takes it");
        assert!(
            got_inside > 0 || end.cause == End::BrokeIn,
            "level {level}: the besieger won without a man ever getting in — \
             {:?} after {ticks} frames",
            end.cause
        );
        println!(
            "level {level}: {:?} at {ticks} frames, inside {got_inside}, \
             gate {} ramparts {} breach {} wall damage {} moat {}",
            end.cause,
            r.siege.gate_breached,
            r.siege.ramparts_breached,
            r.ai.breach_score,
            r.siege.wall_damage,
            r.siege.moat_filled,
        );
        // The rams open a castle with a drawbridge before the catapults are in range.
        // Ablation: the `castle_approach[2]` line of `our_castle_ai_field`, no gate opened at level 3.
        if level >= 3 {
            assert!(r.siege.gate_breached, "level {level}: the rams never opened the gate");
        } else {
            assert!(
                r.sim.cues.loosed(l2_sim::WeaponClass::Catapult) > 0,
                "level {level}: the storming party's catapults never fired"
            );
        }
        walls_struck += r.sim.cues.walls_struck();
    }
    assert!(walls_struck > 0, "no catapult shot was ever counted against a wall");
}

/// Missile units of three at slots 0 and 1 (`Battle_RaiseSideSiege` `0x004801F8`)
/// do not hold a gate alone; pikemen at slot 4 do. The garrison is the player's:
/// `Battle_ChooseSettlement` `0x004A6A30` sends a battle with no human side to
/// `Battle_AutoResolve` `0x004AAD07`; `Battle_UpdateStrengthAdvantage` 00470000.c:6752-6761
/// splits by `ownerIsHuman`. [I] outcome not observed in the original.
/// Ablation: the `state.wall_damage` line of `siege/damage.rs`.
/// Who wins is not asserted. An engaged AI catapult withdraws to `castle_approach[5]` (`00480000.c:1872`),
/// which our stand-in castle invents (`siege/castle.rs`); by seed the siege ends in a break-in or in the besieger's
/// annihilation (C328). `[I]`
/// No knights here: one ordered on out of a fight reaches the keep at frame 3939, before any catapult is in range (#492).
#[test]
fn the_same_besieger_brings_a_wall_down_against_a_castle_held_in_strength() {
    let on_foot: Vec<_> = STORMING_PARTY.iter().copied().filter(|t| t.0 != Troop::Knights).collect();
    let mut r = BattleRunner::deploy_siege(
        siege::our_castle(4),
        96,
        Muster { troops: &on_foot, owner: 1, human: false, mercenaries: None },
        Muster { troops: &[(Troop::Archers, 1_000u32), (Troop::Pikemen, 1_000)], owner: 2, human: true, mercenaries: None },
        4,
    );
    let besiegers = r.living(SIDE_B);
    let mut ticks = 0;
    let end = loop {
        r.run(500);
        ticks += 500;
        if let Some(c) = r.conclusion() {
            break c;
        }
        assert!(ticks < 200_000, "neither side could finish it");
    };
    assert!(r.ai.breach_score > 0, "by a wall the catapults brought down: {end:?} at {ticks}");
    assert!(r.siege.wall_damage > 0, "{end:?} at {ticks}");
    assert!(r.living(SIDE_B) < besiegers, "the idle garrison bled the besieger: {end:?} at {ticks}");
}

/// Seeds 86, 90 and 97 ran past 200,000 frames with men's routes starting inside a parked ram's
/// 3 x 3 (#395); `Path_BuildBlockedMap` (`0x00471F45`) marks those cells for the route search. They end
/// by frame 4000. The marks themselves are held by `runner/movement/tests_engine_route.rs`: without them these seeds end too.
#[test]
fn a_parked_ram_does_not_stall_the_siege() {
    for seed in [86, 90, 97] {
        let mut r = BattleRunner::deploy_siege(
            siege::our_castle(4),
            seed,
            Muster { troops: STORMING_PARTY, owner: 1, human: false, mercenaries: None },
            Muster { troops: &[(Troop::Archers, 1_000u32), (Troop::Pikemen, 1_000)], owner: 2, human: true, mercenaries: None },
            4,
        );
        let mut ticks = 0;
        while r.conclusion().is_none() {
            r.run(500);
            ticks += 500;
            assert!(ticks < 100_000, "seed {seed}: no end after {ticks} frames");
        }
    }
}
