//! C447 `[D]` ours: a save after every battle a person is in. The original autosaves only at a new game and a season's end,
//! `Save_RotateAndWrite` (`0x0049A453`) from `Season_FinishFade` (`0x0049A3E6`) and `Game_NewGame` (`0x00497CED`) [V].

use crate::engagement::SiegePhase;
use crate::game::Game;
use crate::turn::types::{Stage, TurnProgress};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AfterBattle {
    pub(super) due: bool,
    pub save: Option<Vec<u8>>,
}

/// The world as the battle left it, encoded at the first step a save can hold; the app writes it.
pub(super) fn keep_save(game: &mut Game) {
    if !game.after_battle.due || !save_holds(game) {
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

/// C468: a save written now loses nothing, and [`crate::saves::write`] takes it. A battle being fought is in it.
pub fn save_keeps_all(game: &Game) -> bool {
    (game.battle.is_some() || save_holds(game)) && l2_kingdom::save::link_check(&game.kingdom).is_ok()
}

/// A save has no place for a question, a battle waiting behind it, or a season's report on its way to the fade.
fn save_holds(game: &Game) -> bool {
    let Some(p) = game.turn.as_ref() else { return game.battle.is_none() };
    game.battle.is_none()
        && p.question.is_none()
        && p.pending_assault.is_none()
        && p.sorties.is_empty()
        && p.tail.as_ref().is_none_or(|t| t.battle.is_none() && t.report.is_none())
}

pub(crate) fn siege_sweep(game: &Game) -> Option<&SiegePhase> {
    game.turn.as_ref()?.siege.as_ref()
}

/// Phase 2 saved once `Siege_StartPhase` (`0x004A82B9`) has run: the sweep goes on from its cursor. [D] `Stage::Phase`:
/// our whole sweep runs at step 0, and `Stage::Begin` would start it again.
pub(crate) fn resume_sweep(game: &mut Game, sweep: SiegePhase) {
    game.turn = Some(TurnProgress { opening: true, stage: Stage::Phase, siege: Some(sweep), ..TurnProgress::default() });
}
