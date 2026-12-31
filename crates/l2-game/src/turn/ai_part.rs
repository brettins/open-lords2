use l2_kingdom::ai::{self, AiStep};
use l2_kingdom::Kingdom;
use crate::game::Game;

/// `AI_RunTurnStep` (`0x0049A581`) at `aiStep == 0`, `00490000.c:4921-4925`: `Realm_RecountStrength`
/// (`0x0049B42B`), `Realm_UpdateTotals` (`0x0049D1E0`), `offerPending = 0`, `aiStep = 1`, the human's
/// too: `isHuman` guards only the handlers [V].
fn step_zero(game: &mut Game, realm: u8) {
    game.recount_realm(realm);
    update_totals(&mut game.kingdom, realm);
    let r = &mut game.kingdom.realms[realm as usize];
    r.offer_pending = false;
    r.ai_step = 1;
}

/// > `launched_army` **used to be passed `false`**, on the grounds that "it
/// > asks whether the realm found an idle army to start moving, and there are
/// > no armies". There are armies now,
/// > `FUN_004A4E3D(1, realm)`, which is
/// > [`Kingdom::realm_units_moving`](l2_kingdom::Kingdom::realm_units_moving).
///
/// `Turn_AdvancePhase` (`0x0049CE51`) from 3 to 4. `Turn_Tick`'s (`0x0049A010`) phase-4 arm runs every
/// frame while the person decides; each realm's step 0 is its own round-robin call's ([`drive_ai`]) [V]. #578.
pub fn open_players_turn(game: &mut Game) {
    if game.kingdom.turn.players_turn_open {
        return;
    }
    game.ai_granted = false;
    game.kingdom.turn.players_turn_open = true;
}

/// **`Turn_End` (`0x0043AC23`)** — the sidebar's bottom button writes 999 into
/// the local player's `aiStep`, and that is the only thing phase 4 is still
/// waiting for once the AI realms have finished.
pub fn end_players_turn(game: &mut Game) {
    for realm in game.kingdom.realms.iter_mut() {
        if realm.is_human {
            realm.ai_step = l2_kingdom::AI_STEP_DONE;
        }
    }
}

/// Every seated human has pressed End Turn: `aiStep == 999`, as `Turn_End` writes it.
pub fn every_seat_ready(game: &Game) -> bool {
    game.seats.iter().all(|&(_, realm)| {
        let r = game.kingdom.realms.get(realm as usize);
        r.is_none_or(|r| !r.in_play || !r.is_human || r.ai_step >= l2_kingdom::AI_STEP_DONE)
    })
}

pub fn tick_ai_frame(game: &mut Game) {
    open_players_turn(game);
    let mut granted = game.ai_granted;
    let (mut letters, mut sorties) = (Vec::new(), Vec::new());
    drive_ai(game, &mut granted, &mut letters, &mut sorties);
    game.ai_granted = granted;
    post_letters(game, &letters);
    // C311: `FUN_004A60B9`'s `FUN_00437535` sortie, `Battle_BeginFromCampaign` (`0x004A7158`).
    crate::turn::raise_sorties(game, &sorties);
}

/// Every letter the two diplomacy steps compose goes on the ring —
/// `Msg_Enqueue` (`0x00472BC5`), which is [`crate::message::MessageQueue::post`]
/// and drops what is not addressed to this seat.
pub fn post_letters(game: &mut Game, letters: &[l2_kingdom::diplomacy::Letter]) {
    let player = game.player;
    for letter in letters {
        game.messages.post(*letter, player);
    }
}

pub fn drive_ai(
    game: &mut Game,
    granted: &mut bool,
    letters: &mut Vec<l2_kingdom::diplomacy::Letter>,
    sorties: &mut Vec<l2_kingdom::units_tick::Encounter>,
) {
    // AI_RunTurnStep 0x0049A581: one realm a call, the first with strength != 0 from the
    // cursor DAT_0057C944, which moves one past it and wraps 5 -> 1 [V].
    let kingdom = &mut game.kingdom;
    let last = (kingdom.realms.len() - 1).min(5) as u8;
    let mut id = kingdom.turn.ai_cursor;
    for _ in 0..last {
        id = kingdom.turn.ai_cursor;
        kingdom.turn.ai_cursor = if id >= last { 1 } else { id + 1 };
        // 00490000.c:4919 `while (g_realms[uVar1].strength == 0)` [V].
        if kingdom.realms[id as usize].strength != 0 {
            break;
        }
    }
    let id = id as usize;
    // 00490000.c:4920 reads strength before the recount: a lord step 0 eliminates still runs handler 1 [V].
    let Some(before) = kingdom.realms.get(id).filter(|r| r.strength != 0).map(|r| r.ai_step) else { return };
    if before == 0 {
        step_zero(game, id as u8);
    }
    let kingdom = &mut game.kingdom;
    // 00490000.c:4970: `2*realm + 15 <= aiStep && FUN_004A4E3D(1, realm) == 0`; the call,
    // which starts ordered armies, is short-circuited below the threshold [V].
    let r = &kingdom.realms[id];
    // 00490000.c:4927 `isHuman == 0 && aiStep < 999` [V].
    let at_end = !r.is_human && r.ai_step < l2_kingdom::AI_STEP_DONE
        && r.ai_step >= ai::done_threshold(id);
    let marching = at_end && kingdom.realm_units_moving(l2_kingdom::UnitKind::Army, id as u8);
    let step = ai::pending_step(&kingdom.realms[id], id);
    let _finished = ai::run_step(&mut kingdom.realms[id], id, marching);
    if let Some(step) = step {
        run_handler(kingdom, id as u8, step, granted, letters, sorties);
    }
    // native/l2-trace's AI_RunTurnStep record: +0x00 before the call, done at the return.
    let done = kingdom.realms[id].ai_step >= l2_kingdom::AI_STEP_DONE;
    l2_net::trace!("ai", 0x0049A581, "AI_RunTurnStep", realm = id, step = before, done = done);
}

fn run_handler(
    kingdom: &mut Kingdom,
    realm: u8,
    step: AiStep,
    granted: &mut bool,
    letters: &mut Vec<l2_kingdom::diplomacy::Letter>,
    sorties: &mut Vec<l2_kingdom::units_tick::Encounter>,
) {
    match step {
        // `Diplo_AnswerInbox` (`0x004A277D`) ends each of its six answers on
        // `Msg_Enqueue`, so the reply to a letter the person sent reaches him on
        // the recipient's next AI turn. These two returns used to be dropped
        // here, with a comment reading *"`l2-game` has no letter screen yet"* —
        // it has one (`crate::screens::message`), and that stale justification
        // is `docs/decisions.md` C113's shape exactly.
        AiStep::Diplomacy => {
            letters.extend(kingdom.run_ai_inbox(realm));
        }
        // `AI_Diplomacy` (`0x004A0C1D`): `Msg_Enqueue` of 0xB5 (grudge break)
        // and 0xB4 (alliance offer), decomp 004a0000.c:408, :431.
        AiStep::ConsiderWar => {
            letters.extend(kingdom.run_ai_diplomacy(realm));
        }
        AiStep::SetTaxRates => {
            kingdom.run_ai_tax_rates(realm);
            if !*granted {
                kingdom.run_ai_grants();
                *granted = true;
            }
        }
        AiStep::ResourceWants => kingdom.run_ai_resource_wants(realm),
        // **At the stall.** This passed `NoMarket`, so an AI lord's counties
        // never bought a sack or a head: `Ai_FarmStyleArable`/`Grazing`/`Mixed`
        // (`0x004A4052`, `0x004A42E3`, `0x004A440F`) each open with
        // `Ai_BuyGood` lines, and `Ai_BuyGood` (`0x004A4B12`) pays an owned
        // county's bill out of `g_realms[owner].gold`. The same pass runs again
        // at the head of the season — `l2_kingdom::Pass::AiManageFarms`.
        AiStep::ManageFields => {
            kingdom.run_ai_farms_at_the_stall(realm);
        }
        AiStep::BuildCastles => {
            kingdom.run_ai_castles(realm);
        }
        AiStep::ManageArmies => {
            kingdom.run_ai_armies(realm);
        }
        AiStep::RaiseArmy => {
            kingdom.run_ai_raise_army(realm);
        }
        AiStep::SendUnit => {
            kingdom.run_ai_raid(realm);
        }
        AiStep::MoveArmies => {
            sorties.extend(kingdom.run_ai_move_armies(realm).sorties);
        }
        AiStep::ChooseIndustry => kingdom.run_ai_industry(realm),
        // `AI_Taunt` (`0x004A13A6`): `Msg_Enqueue(realm, to, 0xC1|0xC0, variant,
        // '', 0, 0, 0)`, decomp 004a0000.c:502, :521.
        AiStep::Taunt => {
            letters.extend(kingdom.run_ai_taunt(realm).into_iter().map(|t| {
                l2_kingdom::diplomacy::Letter {
                    from: t.from,
                    to: t.to,
                    group: t.group,
                    variant: t.variant,
                    category: l2_kingdom::diplomacy::category::LETTER,
                    county: 0,
                    payload: 0,
                }
            }));
        }
        AiStep::UpdateTotals => update_totals(kingdom, realm),
        AiStep::Nothing => {}
    }
}

/// > [`Units::realm_totals`](l2_kingdom::Units::realm_totals) counts the
/// > realm's armies and their men. They land in realm `+0x2C` and `+0x54`, and
/// > `+0x54` is a score input — so this is the difference between a score that
/// > is the economy's part and a score that is the whole, and every realm's
/// > rank moves the first turn anybody raises an army.
fn update_totals(kingdom: &mut Kingdom, realm: u8) {
    let (armies, total_men) = kingdom.campaign.units.realm_totals(realm);
    ai::update_realm_totals(
        &mut kingdom.realms[realm as usize],
        &kingdom.counties,
        kingdom.county_count,
        realm,
        armies,
        total_men,
    );
}

