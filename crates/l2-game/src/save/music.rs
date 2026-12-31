//! `Save_Write` (`0x004ADE93`) stores the two battle music toggles, `g_battleTrackField` (`0x00553D28`) and
//! `g_battleTrackSiege` (`0x00553540`), as blocks 195 and 196 of the table at `0x004DE960` `[V]`. C381, #557.

use l2_net::{Canonical, CodecError, Reader};

use crate::audio::track::BattleCycle;
use crate::game::Game;

/// The first `l2_game::save::VERSION` with the section.
const SINCE: u32 = 17;

pub(super) fn encode(game: &Game, out: &mut Canonical) {
    out.section("music");
    out.u8(game.battle_music.field);
    out.u8(game.battle_music.siege);
    out.end_section();
}

/// [D] ours: a save before [`SINCE`] holds no toggle, so both are 0, as `FUN_00497500` (`0x00497500`) leaves them at start-up.
pub(super) fn decode(input: &mut Reader<'_>, game: &mut Game, version: u32) -> Result<(), CodecError> {
    if version >= SINCE {
        game.battle_music = BattleCycle { field: toggle(input)?, siege: toggle(input)? };
    }
    Ok(())
}

fn toggle(input: &mut Reader<'_>) -> Result<u8, CodecError> {
    let at = input.position();
    match input.u8()? {
        n @ (0 | 1) => Ok(n),
        tag => Err(CodecError::BadTag { tag, expected: "battle music toggle", at }),
    }
}
