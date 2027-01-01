//! C447 `[D]` ours: a save after every battle a person is in. The original autosaves only at a new game and a season's end,
//! `Save_RotateAndWrite` (`0x0049A453`) from `Season_FinishFade` (`0x0049A3E6`) and `Game_NewGame` (`0x00497CED`) [V].

use crate::engagement::SiegePhase;
use crate::game::Game;
use crate::turn::types::{pending_question, Stage, TurnProgress};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AfterBattle {
    pub(super) due: bool,
    pub save: Option<Vec<u8>>,
}

/// The world as the battle left it, encoded once no battle waits behind it; the app writes it.
pub(super) fn keep_save(game: &mut Game) {
    if !game.after_battle.due || !between_battles(game) {
        return;
    }
    game.after_battle.due = false;
    if game.net.is_joiner() {
        return;
    }
    // C311: a world `decode` would refuse is not written.
    if let Err(e) = l2_kingdom::save::link_check(&game.kingdom) {
        eprintln!("battle autosave: this game cannot be saved: {e}");
        return;
    }
    // `Game::apply` lends `player` to the seat whose order ended the battle.
    let own = game.local_realm();
    let seat = std::mem::replace(&mut game.player, own);
    game.after_battle.save = Some(crate::save::encode(game));
    game.player = seat;
}

/// C474: there is something to lose, and a save written now would load again (C311).
pub fn worth_saving(game: &Game) -> bool {
    (game.unsaved || game.battle.is_some() || pending_question(game).is_some())
        && l2_kingdom::save::link_check(&game.kingdom).is_ok()
}

/// C451: the newest season's report. Under a battle asked in phase 7 it is still in the turn's tail, not in `last_report`.
pub(crate) fn newest_report(game: &Game) -> Option<&l2_kingdom::SeasonReport> {
    let held = game.turn.as_ref().and_then(|p| p.tail.as_ref()?.report.as_ref());
    held.or(game.last_report.as_ref())
}

/// No battle asked, fought or waiting, and no season's report on its way to the fade.
pub(crate) fn between_battles(game: &Game) -> bool {
    let Some(p) = game.turn.as_ref() else { return game.battle.is_none() };
    game.battle.is_none()
        && p.question.is_none()
        && p.pending_assault.is_none()
        && p.sorties.is_empty()
        && p.tail.as_ref().is_none_or(|t| t.battle.is_none() && t.report.is_none())
}

/// C474: sets [`TurnProgress::idle`], so the turn in hand ends once its battles are settled. `advance` drops an idle
/// turn before its tail, so the tail's battle joins the queue.
pub(crate) fn end_after_battles(game: &mut Game) {
    if let Some(p) = game.turn.as_mut() {
        p.sorties.extend(p.tail.as_mut().and_then(|t| t.battle.take()));
        p.idle = true;
    }
}

pub(crate) fn siege_sweep(game: &Game) -> Option<&SiegePhase> {
    game.turn.as_ref()?.siege.as_ref()
}

/// Phase 2 saved once `Siege_StartPhase` (`0x004A82B9`) has run: the sweep goes on from its cursor. [D] `Stage::Phase`:
/// our whole sweep runs at step 0, and `Stage::Begin` would start it again.
pub(crate) fn resume_sweep(game: &mut Game, sweep: SiegePhase) {
    game.turn = Some(TurnProgress { opening: true, stage: Stage::Phase, siege: Some(sweep), ..TurnProgress::default() });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::turn::types::Tail;
    use l2_kingdom::units_tick::Encounter;

    /// Ablation: the `sorties.extend` line in `end_after_battles`.
    #[test]
    fn a_battle_still_in_the_tail_is_asked_before_the_turn_ends() {
        let [first, last] = [1, 3].map(|county| Encounter { mover: 1, occupant: 2, county });
        let mut g = Game::new(1);
        let tail = Some(Tail { contacts: Vec::new(), report: None, battle: Some(last) });
        g.turn = Some(TurnProgress { sorties: vec![first], tail, stage: Stage::Tail, ..TurnProgress::default() });
        end_after_battles(&mut g);
        assert_eq!(g.turn.unwrap().sorties, [first, last]);
    }
}
