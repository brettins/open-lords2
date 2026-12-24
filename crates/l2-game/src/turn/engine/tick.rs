#![allow(unused_imports)]
use super::*;
use super::control::*;
use super::battle::*;
use super::*;
use super::types::*;
use super::battle::*;
use super::ai_part::*;
use super::tests::*;
use l2_kingdom::ai::{self, AiStep};
use l2_kingdom::conquest::Attack;
use l2_kingdom::phase::{Phase, PhaseWait};
use l2_kingdom::units_tick::{Contact, Encounter};
use l2_kingdom::victory::Outcome;
use l2_kingdom::{Kingdom, SeasonReport};
use crate::engagement::{self, Answer, BattleReport, SiegePhase};
use crate::game::Game;

/// `Siege_Link` (`0x004A7E0A`) `004a0000.c:3291`: `if (owner == g_localPlayer) g_screenId = 0x1d` [V].
/// `:3294` `g_siegeScreenUnit = unit;` on every call: the last siege of a sweep has the screen [V].
pub(super) fn ask_siege(game: &mut Game, contacts: &[Contact]) {
    use l2_kingdom::conquest::CastleArrival;
    let units = &game.kingdom.campaign.units;
    let laid = contacts.iter().rev().find_map(|c| {
        let Contact::CastleBuilding { unit, arrival: CastleArrival::Siege(Ok(())), .. } = *c else {
            return None;
        };
        (units.get(unit)?.owner == game.player).then_some(unit)
    });
    if laid.is_some() {
        game.siege_ask = laid;
    }
}

pub(super) fn raise_idle_battle(game: &mut Game, e: Encounter) {
    use l2_kingdom::battle::Settlement;
    let settlement = l2_kingdom::battle::settlement(
        &game.kingdom.campaign.units,
        e.mover,
        e.occupant,
        game.kingdom.options.fight_humans_only_byte,
    );
    // [D] ours: a later `Battle_BeginFromCampaign` in the frame overwrites `g_battleArmyA/B` (004a0000.c:2973-2975) and the first prompt is lost; here it waits, so each human is asked.
    if settlement == Settlement::Prompt {
        if let Some(p) = game.turn.as_mut() {
            p.sorties.push(e);
            return;
        }
    }
    if settlement == Settlement::Silently || game.turn.is_some() {
        let attack = Attack::Battle { attacker: e.mover, defender: e.occupant };
        let seed = battle_seed(&game.kingdom, e);
        let answer = game.field_policy;
        let report = engagement::resolve(&mut game.kingdom, attack, e.county, answer, seed);
        record(game, report);
        return;
    }
    game.turn = Some(TurnProgress { idle: true, ..TurnProgress::default() });
    let q = Question { county: e.county, ..question_for(game, e.mover, e.occupant, None) };
    if settlement == Settlement::Prompt {
        game.turn.as_mut().expect("just installed").question = Some(q);
        return;
    }
    let answer = game.field_policy;
    settle_question(game, q, answer);
}

/// The sorties `County_MakeIndependent` (`0x004AC3C6`) hands up in the season pass. B325 [V]: phase 7's
/// fade (`FUN_004B0CB4`, `004b0000.c:418`) overwrites screen `0x12`, so the original never asks one.
/// [D] ours: a dropped sortie skips the battle sound and `Army_ClearBattleSlots`,
/// which `Battle_BeginFromCampaign` runs (`004a0000.c:2976`, `:2996-3001`) before the fade [V].
fn seasonal_sorties(game: &Game, report: Option<&SeasonReport>) -> Vec<Encounter> {
    let asks = game.kingdom.options.quirks.is_fixed(l2_net::Quirk::SeasonSortieIsNeverAsked);
    let units = &game.kingdom.campaign.units;
    let fixed = game.kingdom.options.fight_humans_only_byte;
    let silent_or_reported = |e: &&Encounter| {
        asks || l2_kingdom::battle::settlement(units, e.mover, e.occupant, fixed) != l2_kingdom::battle::Settlement::Prompt
    };
    report.iter().flat_map(|r| &r.sorties).filter(silent_or_reported).copied().collect()
}

/// **The sortie** — `FUN_00437535`'s tail, the body of `Army_LeaveCastle`
/// (`0x004374C4`):
///
/// `Battle_BeginFromCampaign` (`0x004A7158`) takes the marching garrison as
/// `g_battleArmyA` and the besieger as `g_battleArmyB`; the caller overwrites `g_battleCounty`
/// with the castle's county only when the screen opens (`00430000.c:4171`). A silent sortie keeps
/// the unit's county, not reproduced: `docs/bugs.md` N326 [I].
pub(crate) fn raise_sortie(game: &mut Game, garrison: usize, besieger: usize, county: u8) {
    raise_idle_battle(game, Encounter { mover: garrison, occupant: besieger, county });
}

/// One [`raise_sortie`] for each besieged garrison that `County_MakeIndependent` (`0x004AC3C6`)
/// marched out in the tick that returned `sorties`.
pub fn raise_sorties(game: &mut Game, sorties: &[Encounter]) {
    for e in sorties {
        raise_sortie(game, e.mover, e.occupant, e.county);
    }
}

pub(in crate::turn) fn run_phase_tick(game: &mut Game) {
    let phase = game.kingdom.turn.phase;
    let mut ai_sorties = Vec::new();
    if phase == Phase::PlayersTurn {
        let mut granted = game.turn.as_ref().is_some_and(|p| p.granted);
        let mut letters = Vec::new();
        drive_ai(&mut game.kingdom, &mut granted, &mut letters, &mut ai_sorties);
        if let Some(p) = game.turn.as_mut() {
            p.granted = granted;
        }
        super::super::ai_part::post_letters(game, &letters);
    }
    let settled = settled(&mut game.kingdom, phase);
    let (tick, mut report) = game.kingdom.tick_open(settled);
    // `Battle_Frame` `004b0000.c:6940-6941`: `Turn_Tick(); Units_Tick();`, so phase 7's
    // `Season_Advance` (`0x00448440`, `00490000.c:4718`) enqueues ahead of the frame's unit letters [V].
    if let Some(report) = &report {
        crate::season_letters::post(game, report);
    }

    // `Turn_Tick` phase 7, 00490000.c:4718: `Season_Advance` fights its sortie ahead of `Units_Tick` (004b0000.c:6940) [V].
    // Issue #382: `tick_open` stops before `Mercenary_AdvanceAll`; the reset (00490000.c:4720) follows the fight [V].
    // The original fights it inside `Season_Advance`, before the population and history passes [D], issue #44.
    // An asked sortie (`Quirk::SeasonSortieIsNeverAsked` fixed) is fought after `finish_season` and keeps its charge [D].
    raise_sorties(game, &seasonal_sorties(game, report.as_ref()));
    if let Some(report) = report.as_mut() {
        game.kingdom.finish_season(report);
    }
    game.kingdom.tick_close(&tick);
    if !game.kingdom.options.quirks.is_fixed(l2_net::Quirk::SeasonSortieIsNeverAsked) {
        // B325: the reported scroll (`g_screenId = 0x13`, 004a0000.c:2988) is overwritten by the fade's 0x23 too [V].
        if let Some(p) = game.turn.as_mut() {
            p.unseen = None;
        }
    }
    let moved = game.sweep_units();
    // `DAT_00553210`, the invasion tip's flag. See `crate::tip`.
    game.tips.note_incursions(&moved.incursions, game.player);
    crate::arrival::post(game, &moved.posted);
    // C311: `FUN_004A60B9`'s sorties first, from the AI step that ran before the tick.
    let sorties: Vec<Encounter> = ai_sorties
        .iter()
        .chain(&moved.sorties)
        .copied()
        .collect();
    raise_sorties(game, &sorties);
    ask_siege(game, &moved.contacts);
    let Some(p) = game.turn.as_mut() else { return };
    p.steps += moved.stepped;
    p.stage = Stage::Tail;
    p.tail = Some(Tail { battle: moved.battle(), contacts: moved.contacts, report });
}

/// `Siege_LaunchAssault` (`0x004A8AAB`) from the siege screen's *Proceed*: the battle-choice screen, or
/// `L2.eng` 281 and a lifted siege. Unlike the phase-2 arm it leaves `DAT_0055403C` alone [V].
pub fn launch_assault(game: &mut Game, army: usize) {
    use l2_kingdom::battle::Settlement;
    let (owner, county) = game.kingdom.campaign.units.get(army).map_or((0, 0), |u| (u.owner, u.besieging_county));
    let assault = {
        let Kingdom { counties, campaign, .. } = &mut game.kingdom;
        l2_kingdom::siege::assault(counties, &mut campaign.units, army)
    };
    match assault {
        l2_kingdom::siege::Assault::NoEngines => {
            // 004a0000.c:3678 `Msg_Enqueue(0, owner, 0x119, 0, 0x10, besiegingCounty, 0, 0)` [V].
            let record = crate::message::Record {
                to: owner,
                group: 0x119,
                category: crate::message::category::COUNTY_TALL,
                county,
                ..Default::default()
            };
            let player = game.local_realm();
            game.messages.enqueue(record, player);
        }
        l2_kingdom::siege::Assault::Battle { attacker, defender, castle_level } => {
            let seed = siege_seed(&game.kingdom);
            let settlement = SiegePhase::settlement(&game.kingdom, assault).map(|(_, _, s)| s);
            let answer = game.field_policy;
            // [D] 004a0000.c:3656-3660 opens screen 0x12 whatever the turn is doing; a running turn asks at once, or queues behind the open question and the queued battles like `raise_idle_battle` (issue #385).
            if let Some(p) = game.turn.as_mut().filter(|_| settlement == Some(Settlement::Prompt)) {
                if p.question.is_some() || !p.sorties.is_empty() {
                    p.sorties.push(Encounter { mover: attacker, occupant: defender, county });
                } else {
                    let q = question_for(game, attacker, defender, Some(castle_level));
                    game.turn.as_mut().expect("checked").question = Some(q);
                }
                return;
            }
            if settlement == Some(Settlement::Silently) || game.turn.is_some() {
                let report = engagement::resolve_siege(&mut game.kingdom, assault, answer, seed);
                record(game, report);
                return;
            }
            game.turn = Some(TurnProgress { idle: true, ..TurnProgress::default() });
            let q = question_for(game, attacker, defender, Some(castle_level));
            if settlement == Some(Settlement::Prompt) {
                game.turn.as_mut().expect("just installed").question = Some(q);
            } else {
                settle_question(game, q, answer);
            }
        }
        l2_kingdom::siege::Assault::NoSiege => {}
    }
}

pub(super) fn pump_siege(game: &mut Game) {
    let Some(mut phase) = game.turn.as_mut().and_then(|p| p.siege.take()) else { return };
    let Some(assault) = phase.next(&mut game.kingdom) else {
        return;
    };
    // `Turn_Tick`'s phase-2 arm: `DAT_0055403C = 0; Siege_LaunchAssault(…)`.
    game.turn_clock.assault_launched();
    let seed = siege_seed(&game.kingdom);
    let level = match assault {
        l2_kingdom::siege::Assault::Battle { castle_level, .. } => Some(castle_level),
        _ => None,
    };

    let question = SiegePhase::settlement(&game.kingdom, assault).and_then(|(a, d, s)| {
        (s == l2_kingdom::battle::Settlement::Prompt).then(|| question_for(game, a, d, level))
    });
    match question {
        Some(q) => {
            let p = game.turn.as_mut().expect("pump runs inside a turn");
            p.siege = Some(phase);
            p.pending_assault = Some(assault);
            p.question = Some(q);
        }
        None => {
            let report = phase.settle(&mut game.kingdom, assault, game.field_policy, seed);
            let p = game.turn.as_mut().expect("pump runs inside a turn");
            p.siege = Some(phase);
            record(game, report);
        }
    }
}

fn settled(kingdom: &mut Kingdom, phase: Phase) -> bool {
    match phase.wait() {
        PhaseWait::Units(kind) => !kingdom.units_moving(kind),
        PhaseWait::Sieges => true,
        PhaseWait::Steps(_) | PhaseWait::AllRealmsDone | PhaseWait::Immediate => true,
    }
}

pub(crate) fn siege_seed(kingdom: &Kingdom) -> u64 {
    let mut z = (kingdom.turn_count as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ 0x5165_6765_0000_0002;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}


