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

/// `Unit_EnterOccupiedTile`'s rung 3 is *"same owner — merge, but only on an
/// explicit merge order"*,
/// army walks over its own. Ours stops (`Contact::Blocked`'s own note). The
/// question it stops on is the original's: `Map_ConfirmMoveOrder`
/// (`0x004A9252`) raises `L2.eng` 10/5 *"Combine armies?"* off
/// `g_hoverMergeUnit` and `MoveOrder_ConfirmCombine` (`0x004A975D`) merges into
/// the standing unit. **When** we ask is ours — [`Game::combine_ask`].
pub(super) fn ask_combine(game: &mut Game, contacts: &[Contact]) {
    if game.combine_ask.is_some() {
        return;
    }
    let units = &game.kingdom.campaign.units;
    game.combine_ask = contacts.iter().find_map(|c| {
        let Contact::Blocked { mover, occupant } = *c else { return None };
        let (m, o) = (units.get(mover)?, units.get(occupant)?);
        let mine = |u: &l2_kingdom::Unit| {
            u.owner == game.player && u.kind == l2_kingdom::unit::UnitKind::Army
        };
        (mine(m) && mine(o)).then_some((mover, occupant))
    });
}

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

/// **The sortie** — `FUN_00437535`'s tail, the body of `Army_LeaveCastle`
/// (`0x004374C4`):
///
/// `Battle_BeginFromCampaign` (`0x004A7158`) takes the marching garrison as
/// `g_battleArmyA` and the besieger as `g_battleArmyB`; the caller then
/// **overwrites `g_battleCounty`** with the castle's county.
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

pub(super) fn run_phase_tick(game: &mut Game) {
    let phase = game.kingdom.turn.phase;
    if phase == Phase::PlayersTurn {
        let mut granted = game.turn.as_ref().is_some_and(|p| p.granted);
        let mut letters = Vec::new();
        drive_ai(&mut game.kingdom, &mut granted, &mut letters);
        if let Some(p) = game.turn.as_mut() {
            p.granted = granted;
        }
        super::super::ai_part::post_letters(game, &letters);
    }
    let settled = settled(&mut game.kingdom, phase);
    let (_, report) = game.kingdom.tick(settled);
    // `Battle_Frame` `004b0000.c:6940-6941`: `Turn_Tick(); Units_Tick();`, so phase 7's
    // `Season_Advance` (`0x00448440`, `00490000.c:4718`) enqueues ahead of the frame's unit letters [V].
    if let Some(report) = &report {
        crate::season_letters::post(game, report);
    }

    let moved = game.sweep_units();
    // `DAT_00553210`, the invasion tip's flag. See `crate::tip`.
    game.tips.note_incursions(&moved.incursions, game.player);
    crate::arrival::post(game, &moved.posted);
    let sorties: Vec<Encounter> =
        report.iter().flat_map(|r| &r.sorties).chain(&moved.sorties).copied().collect();
    raise_sorties(game, &sorties);
    ask_siege(game, &moved.contacts);
    let Some(p) = game.turn.as_mut() else { return };
    p.steps += moved.stepped;
    p.stage = Stage::Tail;
    p.tail = Some(Tail { battle: moved.battle(), contacts: moved.contacts, report });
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


