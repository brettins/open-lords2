//! `Siege_TickPhase` (`0x004A84BA`)'s cursor, `g_siegeCursor` (`0x0057CAD4`), is in the original's save and
//! `Turn_Tick` (`0x0049A010`) goes on from it `[V]`. C447.

use super::LoadError;
use crate::engagement::SiegePhase;
use crate::game::Game;
use l2_net::{Canonical, Reader};

/// The first `l2_game::save::VERSION` with the section.
const SINCE: u32 = 22;

/// [D] only between two sieges: under a question or a battle the cursor stands on the one being settled, and our save
/// holds neither the question nor the turn. `Save_Write` (`0x004ADE93`) writes the cursor whatever the turn is doing `[V]`.
pub(super) fn encode(game: &Game, out: &mut Canonical) {
    out.section("siege-sweep");
    let between = game.battle.is_none() && crate::turn::pending_question(game).is_none();
    let sweep = between.then(|| crate::turn::siege_sweep(game)).flatten();
    out.option(sweep, |c, s| s.encode(c));
    out.end_section();
}

/// [D] ours: an older save holds no cursor, so the sweep starts again.
pub(super) fn decode(input: &mut Reader<'_>, game: &mut Game, version: u32) -> Result<(), LoadError> {
    if version >= SINCE {
        if let Some(sweep) = input.option(SiegePhase::decode)? {
            crate::turn::resume_sweep(game, sweep);
        }
    }
    Ok(())
}
