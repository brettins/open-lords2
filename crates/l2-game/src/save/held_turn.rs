//! C474 `[D]` ours: the turn in hand while a battle is asked, fought or waiting, so a load asks again and the turn goes on.
//! No load of the original opens the question: `g_screenId` is in no block, and `Game_StartTurnClock` (`0x004976A1`) sets it to 0 `[V]`.

use super::LoadError;
use crate::game::Game;
use crate::turn::{self, sync};
use l2_kingdom::phase::Phase;
use l2_net::{Canonical, Reader};

/// The first `l2_game::save::VERSION` with the section.
const SINCE: u32 = 23;

/// A skirmish has no turn of its own; the one in hand is an earlier game's.
pub(super) fn encode(game: &Game, out: &mut Canonical) {
    out.section("held-turn");
    let skirmish = game.battle.as_ref().is_some_and(|b| b.skirmish);
    let held = game.turn.as_ref().filter(|_| !skirmish && !turn::between_battles(game));
    out.option(held, sync::encode);
    out.end_section();
}

pub(super) fn decode(input: &mut Reader<'_>, game: &mut Game, version: u32) -> Result<(), LoadError> {
    if version >= SINCE {
        if let Some(held) = input.option(sync::decode)? {
            game.turn = Some(held);
        }
    }
    Ok(())
}

/// A load in phase 4 gives the person their turn again: `FUN_004976A1` writes `aiStep = 1` over `Turn_End`'s 999
/// (`00490000.c:3114-3118`) `[V]`. So the turn in hand ends with its battles.
pub(super) fn reopen_players_turn(game: &mut Game) {
    if game.kingdom.turn.phase == Phase::PlayersTurn {
        turn::end_after_battles(game);
    }
}
