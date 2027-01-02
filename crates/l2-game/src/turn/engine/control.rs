use super::*;
use super::tick::*;
use super::battle::*;
use l2_kingdom::phase::Phase;
use l2_kingdom::units_tick::Encounter;
use crate::engagement::{self, Answer, BattleReport, SiegePhase};
use crate::game::Game;

/// Headless End Turn, player's turn to player's turn: phases 4-7, then 1-3 to the
/// wait in phase 4 (`Turn_Tick` `0x0049A010`); prompts take `field_policy`.
pub fn end_turn(game: &mut Game) -> Option<TurnOutcome> {
    let before = open_headless(game)?;
    let mut outcome = match advance(game, Resume::Start, false) {
        TurnStep::Done(outcome) => *outcome,
        _ => return None,
    };
    let after = open_headless(game)?;
    for p in [before, after].into_iter().flatten() {
        merge(&mut outcome, p);
    }
    Some(outcome)
}

/// Turn_Tick 0x0049A010 phase 2's Siege_TickPhase fights inside the call too; kept.
fn merge(outcome: &mut TurnOutcome, p: TurnProgress) {
    outcome.ticks += p.ticks;
    outcome.steps += p.steps;
    outcome.contacts.extend(p.contacts);
    outcome.pending_battles.extend(p.pending_battles);
    outcome.battles.extend(p.reports);
}

/// Headless, to the instant `Season_FinishFade` (`0x0049A3E6`) calls
/// `Save_RotateAndWrite`: after phase 7's `Turn_AdvancePhase`, `g_turnPhase == 1` [V].
pub fn end_turn_to_autosave(game: &mut Game) -> Option<TurnOutcome> {
    let before = open_headless(game)?;
    let TurnStep::Done(mut outcome) = advance(game, Resume::Start, false) else { return None };
    if let Some(p) = before {
        merge(&mut outcome, p);
    }
    Some(*outcome)
}

/// Runs phases 1-3 headless if the machine is short of phase 4.
pub fn reach_players_turn(game: &mut Game) -> Option<()> {
    open_headless(game).map(|_| ())
}

/// Headless, the autosave to the wait in phase 4 (`Turn_Tick` `0x0049A010` phases 1-3); the battles fought.
pub fn end_turn_opening(game: &mut Game) -> Option<Vec<BattleReport>> {
    Some(open_headless(game)?.map(|p| p.reports).unwrap_or_default())
}

fn open_headless(game: &mut Game) -> Option<Option<TurnProgress>> {
    if game.kingdom.turn.phase == Phase::PlayersTurn && !turn_opening(game) {
        return Some(None);
    }
    if game.turn.is_none() {
        game.turn = Some(TurnProgress { opening: true, ..TurnProgress::default() });
    }
    if !matches!(advance(game, Resume::Start, false), TurnStep::Running) {
        return None;
    }
    Some(game.turn.take())
}

pub fn begin_turn(game: &mut Game) -> TurnStep {
    advance(game, Resume::Start, true)
}

/// Phases 1-3 up to the wait in phase 4 — `Turn_Tick` (`0x0049A010`) runs them after the
/// season's fade and before the person's turn [V]; they end at `Turn_AdvancePhase` into 4.
pub fn open_turn(game: &mut Game) -> TurnStep {
    if game.turn.is_none() {
        game.turn = Some(TurnProgress { opening: true, ..TurnProgress::default() });
    }
    advance(game, Resume::Start, true)
}

/// [`resume_sweep`] for an original save, which holds `g_siegeCursor` (`0x0057CAD4`) alone; `Turn_Tick` (`0x0049A010`) goes on from it `[V]`.
pub fn resume_siege(game: &mut Game, at: usize) {
    resume_sweep(game, SiegePhase::resume(at));
}

pub fn answer_battle(game: &mut Game, answer: Answer) -> TurnStep {
    advance(game, Resume::Answer(answer), true)
}

/// **The player pressed the thumb up on screen `0x12`** — `FUN_0043B593` with
/// `g_uiHotspotId == 1`, which calls `Battle_Start` (`0x004778A0`).
/// `realm` is the issuing seat's (`Game::apply` swaps it into `player`); it
/// is hashed as `LiveBattle::owner`, so a bystander seat or a second take is
/// refused. `docs/netcode.md` §6.
pub fn take_the_field(game: &mut Game) -> bool {
    let realm = game.player;
    let Some(q) = pending_question(game) else { return false };
    // A seat without the thumbs (`Question::choice_for` ≠ 1) is refused too.
    if game.battle.is_some() || (game.seated() && q.choice_for(game, realm) != 1) {
        return false;
    }
    let multiplayer = game.multiplayer;
    let seed = if q.is_siege {
        siege_seed(&game.kingdom)
    } else {
        battle_seed(
            &game.kingdom,
            Encounter { mover: q.attacker, occupant: q.defender, county: q.county },
        )
    };
    let Some(runner) =
        engagement::begin_fight_in(&mut game.kingdom, q.attacker, q.defender, q.castle_level, seed, multiplayer)
    else {
        return false;
    };
    game.battle = Some(Box::new(crate::battlefield::LiveBattle::new(
        runner,
        q.attacker,
        q.defender,
        q.county,
        q.castle_level,
        realm,
        q.choice_owner,
    )));
    true
}

/// * **it ended** — `Battle_CheckOutcome` (`0x00477DFC`) —
///   the simulation produced are written back;
/// * **the player gave up with B381 kept, or autocalculated with B76 kept too** — `FUN_0043BE65`, which runs
///   `Battle_AutoResolve` and **never calls `Battle_WriteBackCasualties`**. So
/// every man killed so far is unkilled,
///   armies as they walked on. Reproduced by dropping the runner on the floor
///   and answering [`Answer::Decline`], which is the same autocalc.
///
/// Re-read at the instruction level, because this is the
/// line that reads like the seam being broken. `Battle_WriteBackCasualties`
/// (`0x0047F474`) has **five call sites in the whole binary**: two in
/// `Battle_CheckOutcome`'s post-banner arm, two in `FUN_004782C5`'s, and one in
/// `FUN_0043BDCD` — and that last one is inside `if (g_multiplayer != 0)`. The
/// single-player arm of the same `if` calls `FUN_0043BE65` and writes nothing
/// back. So **the same Autocalc button keeps the casualties in a network game
/// and throws them away in a solo one**; the Retreat confirms have no such arm
/// at all and discard in both. `docs/bugs.md` B76. Ours writes a network
/// Autocalc's casualties, and a single-player one's with B76 or B381 fixed (C445), back when the order lands ([`write_back`]), before this runs. C417.
///
/// It is worth stating what this does *not* mean,
/// and wrong. A battle fought to its conclusion writes back — that is
/// [`engagement::conclude_fight`], asserted by three tests that go red if the
/// write-back is ablated. A battle between two AI realms never reaches the
/// simulation at all and is settled by the autocalc, which writes the survivors
/// into the campaign records as its whole purpose. **Only the early exit
/// discards**, and only here. `docs/decisions.md` C71.
pub fn finish_battle(game: &mut Game) -> TurnStep {
    hold_question(game);
    let Some(live) = game.battle.take() else { return TurnStep::Stuck };
    if live.autocalc {
        return answer_battle(game, Answer::Decline);
    }
    let seed = 0;
    let report = engagement::resolve_fought(
        &mut game.kingdom,
        live.attacker,
        live.defender,
        live.county,
        live.castle_level,
        seed,
        live.runner,
    );
    let Some(p) = game.turn.as_mut() else { return TurnStep::Stuck };
    p.question = None;
    let staged = p.pending_assault.take();
    if staged.is_some() {
        p.pending_assault = None;
    }
    record(game, report);
    advance(game, Resume::Start, true)
}

/// A battle loaded from a save has no turn in hand; FUN_004782C5 0x004782C5 still runs
/// Battle_ReturnToCampaign(1) and screen 0x13 (`00470000.c:3452-3459`) [V].
fn hold_question(game: &mut Game) {
    let Some(live) = game.battle.as_deref().filter(|_| game.turn.is_none()) else { return };
    let county = live.county;
    let q = question_for(game, live.attacker, live.defender, live.castle_level);
    game.turn = Some(TurnProgress { idle: true, question: Some(Question { county, ..q }), ..TurnProgress::default() });
}

/// `Battle_WriteBackCasualties` (`0x0047F474`) with the battle still in hand. The question keeps the
/// armies that marched on for the report, as `DAT_00568420` / `DAT_0056843C` do [V]. C417.
pub(crate) fn write_back(game: &mut Game) {
    // [D] ours: a skirmish has no campaign records here. The original fills `g_units[1]` and `[2]`
    // (`FUN_0042BA40`, 0x0042BA40; the men, `Skirmish_FillArmies`, 0x0042BF46) and writes them back without a test of `DAT_0057A0F0` [V].
    if game.battle.as_deref().is_none_or(|b| b.skirmish) {
        return;
    }
    hold_question(game);
    if let Some(b) = game.battle.as_deref() {
        engagement::write_casualties(&mut game.kingdom, b.attacker, b.defender, &b.runner);
    }
}

pub fn dismiss_report(game: &mut Game) -> TurnStep {
    advance(game, Resume::Dismiss, true)
}

pub fn tick_turn(game: &mut Game) -> TurnStep {
    if game.turn.is_none() {
        return TurnStep::Stuck;
    }
    advance(game, Resume::Start, true)
}

/// The original's main loop is `if ((g_battlePhase == 0) && (ticksDue != 0))
/// { Turn_Tick(); Units_Tick(); }` and it runs *whenever the game is up*, not
/// only while a turn is being wound on (`docs/decisions.md` C35 quotes the call
/// site). That is what makes an army the player has just ordered walk away
/// while he watches, — the
/// second half of *"can't seem to move my army"*, and indistinguishable from
/// the order having been ignored.
///
/// `docs/decisions.md` C115.
///
/// `Battle_ChooseSettlement` (`0x004A6A30`) has no opinion about which frame an
/// army arrived on. `Units_Tick` is called from the frame loop next to
/// `Turn_Tick` (`docs/decisions.md` C35), `Unit_EnterOccupiedTile` and
/// `Army_AttackCounty` call the gate from inside it,
/// `g_screenId = 0x12` on the spot — the campaign then stands still because
/// `Units_Tick`'s own latch abandons the sweep.
pub fn tick_units_only(game: &mut Game) -> usize {
    let moved = game.sweep_units();
    game.tips.note_incursions(&moved.incursions, game.player);
    crate::arrival::post(game, &moved.posted);
    let stepped = moved.stepped;
    if let Some(e) = moved.battle() {
        raise_idle_battle(game, e);
    }
    raise_sorties(game, &moved.sorties);
    // Units_Tick 00460000.c:4000 -> Unit_Step :4404 -> Siege_Link 0x004A7E0A, on every frame [V].
    ask_siege(game, &moved.contacts);
    stepped
}

fn advance(game: &mut Game, resume: Resume, interactive: bool) -> TurnStep {
    if game.turn.is_none() {
        for (id, realm) in game.kingdom.realms.iter().enumerate() {
            game.gold_last[id] = realm.gold;
        }
        game.turn = Some(TurnProgress::default());
    }
    let mut input = resume;

    loop {
        if interactive {
            after_battle::keep_save(game);
        }
        // [D] C431: in a network game the report is each seat's own to close. In the original it stops the
        // world, `DAT_004E31B0[0x13]` is 1, for five seconds at most, `Battle_ReportTimedOut` (`0x004BBF15`) [V].
        if interactive && game.multiplayer {
            if let Some(r) = game.turn.as_mut().and_then(|p| p.unseen.take()) {
                // C403: a seat set back a few ticks by a new host meets its last battle again.
                if !game.net.reports.contains(&r) {
                    game.net.reports.push(r);
                }
                continue;
            }
        }
        if game.turn.as_ref().is_some_and(|p| p.unseen.is_some()) {
            if !interactive || input == Resume::Dismiss {
                game.turn.as_mut().expect("checked").unseen = None;
                input = Resume::Start;
                continue;
            }
            let r = game.turn.as_ref().and_then(|p| p.unseen.clone()).expect("checked");
            return TurnStep::Report(Box::new(r));
        }

        if let Some(q) = game.turn.as_ref().and_then(|p| p.question) {
            let a = match input {
                Resume::Answer(a) => {
                    input = Resume::Start;
                    a
                }
                _ if interactive => return TurnStep::Ask(q),
                _ => game.field_policy,
            };
            settle_question(game, q, a);
            continue;
        }

        // [D] ours, B325: the queue of `raise_idle_battle`. `Battle_BeginFromCampaign` (0x004A7158)
        // overwrites `g_battleArmyA/B` (004a0000.c:2970-2976) [V]; nothing in the original pops one.
        if let Some(e) = game.turn.as_mut().and_then(|p| (!p.sorties.is_empty()).then(|| p.sorties.remove(0))) {
            raise_battle(game, e, interactive);
            continue;
        }

        if game.turn.as_ref().is_some_and(|p| p.idle) {
            game.turn = None;
            return TurnStep::Running;
        }

        let stage = match game.turn.as_ref() {
            Some(p) => p.stage,
            None => return TurnStep::Stuck,
        };
        match stage {
            Stage::Begin => {
                let p = game.turn.as_mut().expect("checked above");
                if p.ticks >= MAX_TICKS {
                    game.turn = None;
                    return TurnStep::Stuck;
                }
                p.ticks += 1;
                p.stage = Stage::Phase;
                let phase = game.kingdom.turn.phase;
                if game.kingdom.turn.step == 0 {
                    begin_phase(game, phase);
                } else if game.kingdom.turn.step == 1 && phase == Phase::NeutralCounties {
                    neutral_fields(game);
                }
            }
            Stage::Phase => {
                if game.turn.as_ref().is_some_and(|p| p.siege.is_some()) {
                    pump_siege(game);
                    continue;
                }
                run_phase_tick(game);
            }
            Stage::Tail => {
                if let Some(outcome) = finish_tick(game, interactive) {
                    return TurnStep::Done(Box::new(outcome));
                }
                let opened = game.turn.as_ref().is_some_and(|p| {
                    p.opening && p.stage == Stage::Begin && p.question.is_none() && p.unseen.is_none()
                });
                if opened && game.kingdom.turn.phase == Phase::PlayersTurn {
                    // C311: the combine question is asked at order time; headless keeps the progress.
                    if interactive {
                        game.turn.take();
                    }
                    open_players_turn(game);
                    return TurnStep::Running;
                }
                if interactive
                    && game.turn.as_ref().is_some_and(|p| p.stage == Stage::Begin)
                {
                    return TurnStep::Running;
                }
            }
        }
    }
}

fn finish_tick(game: &mut Game, interactive: bool) -> Option<TurnOutcome> {
    let Some(mut tail) = game.turn.as_mut().and_then(|p| p.tail.take()) else {
        if let Some(p) = game.turn.as_mut() {
            p.stage = Stage::Begin;
        }
        return None;
    };
    if let Some(e) = tail.battle.take() {
        if let Some(p) = game.turn.as_mut() {
            p.tail = Some(tail);
        }
        raise_battle(game, e, interactive);
        return None;
    }
    let p = game.turn.as_mut()?;
    p.contacts.extend(tail.contacts.iter().copied());
    p.stage = Stage::Begin;

    let report = tail.report?;
    game.turns_played += 1;
    // C447: the season's own autosave follows, `Season_FinishFade` (`0x0049A3E6`).
    game.after_battle.due = false;
    crate::message::rearm_events(game, &report);
    game.last_report = Some(report.clone());
    game.rank_realms();
    let outcome = if interactive {
        game.campaign.outcome
    } else {
        crate::message::drain(game)
    };
    let p = game.turn.take()?;
    Some(TurnOutcome {
        report,
        ticks: p.ticks,
        outcome,
        steps: p.steps,
        contacts: p.contacts,
        pending_battles: p.pending_battles,
        battles: p.reports,
    })
}

