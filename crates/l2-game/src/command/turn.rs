//! The turn's own questions, answered as orders.

use super::*;
use crate::turn::{self, TurnStep};

/// `Turn_End` (`0x0043AC23`) writes 999 into `aiStep`; the wind-on starts here.
/// Seated, it is the issuing realm's alone — `FUN_004479E9` writes it for a
/// remote seat — and the world waits for every seated human. `docs/netcode.md` §5.
impl Order for EndTurn {
    type Reply = TurnStep;
    fn run(self, game: &mut Game) -> TurnStep {
        if turn::turn_in_flight(game) {
            return TurnStep::Running;
        }
        if game.seated() {
            turn::open_players_turn(game);
            if let Some(r) = game.kingdom.realms.get_mut(game.player as usize) {
                r.ai_step = l2_kingdom::AI_STEP_DONE;
            }
            if !turn::every_seat_ready(game) {
                return TurnStep::Running;
            }
        }
        turn::end_players_turn(game);
        turn::begin_turn(game)
    }
}

/// `Turn_End` from the clock (`0x0049A010` expiry): every seat at once.
pub(crate) fn time_up(game: &mut Game) -> TurnStep {
    if turn::turn_in_flight(game) {
        return TurnStep::Running;
    }
    turn::end_players_turn(game);
    turn::begin_turn(game)
}

impl Order for AnswerBattle {
    type Reply = TurnStep;
    fn run(self, game: &mut Game) -> TurnStep {
        // C431: a second press can arrive with the question gone; `answer_battle` would then open a turn.
        // The question stands while its battle is fought.
        let Some(q) = turn::pending_question(game).filter(|_| game.battle.is_none()) else { return TurnStep::Stuck };
        if !concerns(game, Some((q.attacker_owner, q.defender_owner))) {
            return TurnStep::Stuck;
        }
        let step = turn::answer_battle(game, self.answer);
        hand_to_map(game, step)
    }
}

/// `FUN_0043B593` hotspot 1 → `Battle_Start` (`0x004778A0`).
impl Order for TakeTheField {
    type Reply = bool;
    fn run(self, game: &mut Game) -> bool {
        turn::take_the_field(game)
    }
}

/// `Battle_CheckOutcome` (`0x00477DFC`) or `FUN_0043BE65`'s early exit.
impl Order for FinishBattle {
    type Reply = TurnStep;
    fn run(self, game: &mut Game) -> TurnStep {
        if !concerns(game, super::battle::battle_sides(game)) {
            return TurnStep::Stuck;
        }
        let step = turn::finish_battle(game);
        hand_to_map(game, step)
    }
}

/// `[I]` sim state: an unseen report holds the turn's wind-on, in single player only (C431).
impl Order for DismissReport {
    type Reply = TurnStep;
    fn run(self, game: &mut Game) -> TurnStep {
        // C431: `dismiss_report` with no report pending would open a turn.
        let Some(r) = turn::pending_report(game) else { return TurnStep::Stuck };
        if !concerns(game, Some((r.attacker_owner, r.defender_owner))) {
            return TurnStep::Stuck;
        }
        let step = turn::dismiss_report(game);
        hand_to_map(game, step)
    }
}

/// #493: a season a battle's order ends is the campaign map's to finish: `Turn_Tick` phase 7
/// (`0x0049A010`) starts the fade, `Season_FinishFade` (`0x0049A3E6`) writes the autosave [V].
/// In single player `DismissReport` ends it: a battle settled for a person leaves a report first [I]. In a network game no
/// report waits (C431) and `AnswerBattle` or `FinishBattle` ends it. The original has no
/// such season, its fade covers the prompt: B325, with `Quirk::SeasonSortieIsNeverAsked` fixed.
/// `settle_unseated` ends one too (C388).
pub(crate) fn hand_to_map(game: &mut Game, step: TurnStep) -> TurnStep {
    if let TurnStep::Done(outcome) = &step {
        game.net.done = Some(outcome.clone());
    }
    step
}

/// Seated, a battle's question, field and report are its sides' seats' alone;
/// one with no seated side is anyone's. `[I]` ours, as `take_the_field`'s bystander rule.
pub(crate) fn concerns(game: &Game, sides: Option<(u8, u8)>) -> bool {
    let Some((a, d)) = sides else { return true };
    !game.seated() || game.player == a || game.player == d || game.unseated(a, d)
}

/// C472, `Prefs::map_in_fights`: the sides of a battle other seats fight, in a network game. Presentation: read by
/// this seat's screens alone.
pub(crate) fn others_fight(game: &Game) -> Option<(u8, u8)> {
    let sides = super::battle::battle_sides(game)?;
    (game.net.lockstep && game.prefs.map_in_fights && !concerns(game, Some(sides))).then_some(sides)
}

/// C260: the host hands a seat's realm to the computer, on every seat at one tick.
/// `[D]` `Net_OnSessionEvent` (`0x0043E6A2`) eliminates a departed realm instead.
impl Order for ToComputer {
    type Reply = bool;
    fn run(self, game: &mut Game) -> bool {
        // The host's alone: `Claim::Host`.
        if self.realm == game.player {
            return false;
        }
        let before = game.seats.len();
        game.seats.retain(|&(_, r)| r != self.realm);
        if game.seats.len() == before {
            return false;
        }
        turn::hand_over(game, &[self.realm]);
        // [D] the seats still here had all pressed End Turn: the season goes on.
        let open = game.kingdom.turn.players_turn_open && !turn::turn_in_flight(game);
        if open && turn::every_seat_ready(game) {
            turn::end_players_turn(game);
            let _ = turn::begin_turn(game);
        }
        true
    }
}
