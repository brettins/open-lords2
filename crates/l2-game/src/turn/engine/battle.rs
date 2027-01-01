use super::*;
use l2_kingdom::conquest::Attack;
use l2_kingdom::units_tick::Encounter;
use crate::engagement::{self, Answer, BattleReport};
use crate::game::Game;

/// **The recount is `Realm_RecountStrength` (`0x0049B42B`), the last statement
/// of both of `Battle_ReturnToCampaign`'s branches**, and it is one of only
/// four places in the original where a realm can be eliminated — the only one
/// that fires the instant a realm's last army dies
/// own turn to come round. [`crate::engagement`] cannot make the call, because
/// it needs the county count and the local player and neither is a battle rule;
/// [`l2_kingdom::battle::Aftermath::loser_owner`] carries the argument here,
/// where there is a [`Game`] to raise the *"Defeat!"* letter on and to rank
/// with.
///
/// `l2_kingdom::victory::recount_strength`'s own doc comment has listed the two
/// post-battle sites among its four callers since it was written, and nothing
/// called it from either. `docs/decisions.md` C71.
pub(crate) fn record(game: &mut Game, report: Option<BattleReport>) {
    let Some(report) = report else { return };
    crate::arrival::post_captures(game, &report.aftermath.captures);
    // `Battle_ReturnToCampaign` (`004a0000.c:4747`, `:4794`): `Msg_Enqueue(0, loser, 0x120, 0, 0, 0, 0, 0)` [V].
    if report.aftermath.withdrawal_casualties.is_some() && report.aftermath.loser_destroyed {
        let record = crate::message::Record { to: report.aftermath.loser_owner, group: 0x120, ..Default::default() };
        let player = game.local_realm();
        game.messages.enqueue(record, player);
    }
    game.recount_realm(report.aftermath.loser_owner);
    // `Battle_ReturnToCampaign` (`0x004AB383`, `004a0000.c:4761-4763`, `:4808-4810`): `Diplo_Offend(loser, winner, 20)`
    // follows the recount and enqueues its own warnings [V]. [D] The original does both before `FUN_004AD426`,
    // `Panels_RefreshAll`, `FUN_0049DF48` and `Defence_Disband` (:4813-4815); here `engagement` has run those. C397.
    if let Some((loser, winner)) = report.aftermath.offence {
        let letters = l2_kingdom::diplomacy::offend(
            &mut game.kingdom.realms,
            loser,
            winner,
            l2_kingdom::diplomacy::offence::BATTLE,
        );
        crate::turn::ai_part::post_letters(game, &letters);
    }
    if let Some(p) = game.turn.as_mut() {
        // Battle_ChooseSettlement 0x004A6A30: no ownerIsHuman side returns 0, autocalc, no 0x13 [V].
        if report.settlement != l2_kingdom::battle::Settlement::Silently {
            p.unseen = Some(report.clone());
            game.after_battle.due = true;
        }
        p.reports.push(report);
    }
}

pub(super) fn raise_battle(game: &mut Game, e: Encounter, interactive: bool) {
    let settlement = l2_kingdom::battle::settlement(
        &game.kingdom.campaign.units,
        e.mover,
        e.occupant,
        game.kingdom.options.fight_humans_only_byte,
    );
    let level = queued_assault_level(game, e);
    if interactive && settlement == l2_kingdom::battle::Settlement::Prompt {
        let q = question_for(game, e.mover, e.occupant, level);
        let p = game.turn.as_mut().expect("raised inside a turn");
        p.question = Some(Question { county: e.county, ..q });
        return;
    }
    let answer = game.field_policy;
    settle_question(
        game,
        Question { county: e.county, ..question_for(game, e.mover, e.occupant, level) },
        answer,
    );
}

/// The castle level of a queued `Siege_LaunchAssault` (`0x004A8AAB`) battle: its mover besieges the county where the
/// defender is garrisoned. A sortie's mover is the garrison and besieges nothing. Issue #385.
fn queued_assault_level(game: &Game, e: Encounter) -> Option<u8> {
    let besieging = game.kingdom.campaign.units.get(e.mover)?.besieging_county;
    let county = game.kingdom.counties.get(besieging as usize).filter(|c| besieging != 0 && c.garrison_unit() == e.occupant)?;
    Some(l2_kingdom::siege::assault_castle_level(county))
}

pub(crate) fn question_for(
    game: &Game,
    attacker: usize,
    defender: usize,
    castle_level: Option<u8>,
) -> Question {
    let is_siege = castle_level.is_some();
    let units = &game.kingdom.campaign.units;
    let read = |id: usize| {
        units.get(id).map_or((0u8, 0i32, 0u8, false, [0; l2_kingdom::unit::TROOP_TYPES]), |u| {
            // **`roster_of`, not `u.troops`** — `FUN_004224E7` folds the
            // mercenary band into its own row, because `Mercenary_Hire`
            // (`0x004AC7F3`) put it in `+0x168` and nowhere else.
            (u.owner, u.men, u.besieging_county, u.owner_is_human, crate::engagement::roster_of(u))
        })
    };
    let (attacker_owner, attacker_men, besieged, a_human, attacker_roster) = read(attacker);
    let (defender_owner, defender_men, _, _, defender_roster) = read(defender);
    let county = if is_siege { besieged } else { units.get(defender).map_or(0, |u| u.county) };
    // **`g_battleChoiceOwner`**, and this is `Battle_ChooseSettlement`
// (`0x004A6A30`), because the paraphrase was
    // wrong in the one case that mattered:
    //
    // > **What this cost.** The version here tested `!d_human` where the
    // > original tests `!a_human`,
    // > handed `choice_owner = 2` — the *"your opponent has the choice"* notice,
    // > which `Battle_ChooseSettlement` draws with **zero widgets**
    // > (`DAT_00554408 = 2` only under `choiceOwner == 1`). In the original a
    // > bystander's prompt waits for the multiplayer answer timeout; single
    // > player has no such timeout, so ours waited for ever with the turn
    // > suspended and both armies standing on one tile. **A player besieged by
    // > an AI could not end his turn.** It was unreachable until phase 2 could
    // > raise a siege prompt, which is the shape `docs/agents.md` C27 keeps
    // > describing: a defect nobody could get to is a defect nobody finds.
    //
    // > `docs/decisions.md` `C80`.
    // Seated, `net::frame` asks this on every peer: from the choosing seat, not
    // this peer's, or the world's question differs (`docs/netcode.md` §6). `[I]` ours.
    let me = match game.seated() {
        true => chooser(game, attacker_owner, defender_owner),
        false => game.player,
    };
    let mut choice_owner = 0u8;
    if me == attacker_owner {
        choice_owner = 1;
    }
    if me == defender_owner {
        choice_owner = if a_human { 2 } else { 1 };
    }
    Question {
        attacker,
        defender,
        county,
        is_siege,
        attacker_owner,
        defender_owner,
        attacker_men,
        defender_men,
        attacker_roster,
        defender_roster,
        choice_owner,
        castle_level,
    }
}

/// The seat `question_for` works a seated question out from. `[I]` ours.
pub(crate) fn chooser(game: &Game, attacker_owner: u8, defender_owner: u8) -> u8 {
    // C388: a halted game keeps its seats (`hand_to_ai`), so a seat alone does not show a person.
    let person = game.kingdom.owner_is_human(attacker_owner);
    if person && game.has_seat(attacker_owner) { attacker_owner } else { defender_owner }
}

impl Question {
    /// `g_battleChoiceOwner` as `seat` sees it: the shared value is the
    /// chooser's; the other side reads 2 (group 80 index 2), a bystander 0.
    /// `[I]` ours, `docs/netcode.md` §6: the prompt is presentation.
    pub fn choice_for(&self, game: &Game, seat: u8) -> u8 {
        choice_view(game, self.choice_owner, (self.attacker_owner, self.defender_owner), seat)
    }
}

/// [`Question::choice_for`] for any `(attacker_owner, defender_owner)`: the live battle's too.
pub(crate) fn choice_view(game: &Game, choice_owner: u8, (a, d): (u8, u8), seat: u8) -> u8 {
    if !game.seated() || seat == chooser(game, a, d) {
        return choice_owner;
    }
    match (seat == a || seat == d, choice_owner) {
        (true, 1) => 2,
        (true, c) => c,
        (false, _) => 0,
    }
}

/// Screen 0x13's bracketed counts are `DAT_00568420` / `DAT_0056843C`, which `FUN_004224E7` (`0x004224E7`)
/// writes for the question and `Battle_WriteBackCasualties` (`0x0047F474`) leaves alone [V]. C417.
fn marched_on(mut r: BattleReport, q: &Question) -> BattleReport {
    (r.attacker_men.0, r.defender_men.0) = (q.attacker_men, q.defender_men);
    (r.attacker_roster.0, r.defender_roster.0) = (q.attacker_roster, q.defender_roster);
    r
}

pub(crate) fn settle_question(game: &mut Game, q: Question, answer: Answer) {
    let Some(p) = game.turn.as_mut() else { return };
    p.question = None;
    let staged = p.pending_assault.take();
    if let Some(assault) = staged {
        let Some(mut phase) = p.siege.take() else { return };
        let seed = siege_seed(&game.kingdom);
        let report = phase.settle(&mut game.kingdom, assault, answer, seed);
        let p = game.turn.as_mut().expect("settling inside a turn");
        p.siege = Some(phase);
        record(game, report.map(|r| marched_on(r, &q)));
        return;
    }
    if let Some(castle_level) = q.castle_level {
        // `Siege_LaunchAssault` 0x004A8AAB: the answered assault settles as a siege [V].
        let assault = l2_kingdom::siege::Assault::Battle { attacker: q.attacker, defender: q.defender, castle_level };
        let seed = siege_seed(&game.kingdom);
        let report = engagement::resolve_siege(&mut game.kingdom, assault, answer, seed);
        return record(game, report.map(|r| marched_on(r, &q)));
    }
    let attack = Attack::Battle { attacker: q.attacker, defender: q.defender };
    let seed = battle_seed(
        &game.kingdom,
        Encounter { mover: q.attacker, occupant: q.defender, county: q.county },
    );
    match engagement::resolve(&mut game.kingdom, attack, q.county, answer, seed) {
        Some(report) => record(game, Some(marched_on(report, &q))),
        None => {
            if let Some(p) = game.turn.as_mut() {
                p.pending_battles.push(Encounter {
                    mover: q.attacker,
                    occupant: q.defender,
                    county: q.county,
                });
            }
        }
    }
}

