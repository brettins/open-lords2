//! What `Save_Write` (`0x004ADE93`) stores for a skirmish's ratings sheet, off the block table at
//! `0x004DE960` `[V]`: `g_units` (block 5) with the *Before* copies `FUN_0042C5AD` puts in records
//! 3 and 4, `DAT_00553EFC` and `DAT_00553F34` (blocks 213, 214) naming the local and the foe's record,
//! and `DAT_0056D5CC` (block 215), the opponent. C332, #457.

use l2_net::{Canonical, CodecError, Reader};
use l2_sim::{Side, SIDE_A, SIDE_B};

use crate::battlefield::LiveBattle;
use crate::game::Game;
use crate::screens::ratings::{skirmish_opponent, Snapshot, COLUMNS};

/// The first `l2_game::save::VERSION` with the section.
const SINCE: u32 = 14;

fn running(game: &Game) -> Option<&LiveBattle> {
    game.battle.as_deref().filter(|b| b.skirmish)
}

pub(super) fn encode(game: &Game, out: &mut Canonical) {
    out.section("skirmish");
    let book = running(game).map(|_| &game.battle_master);
    out.option(book, |c, book| {
        c.u8(book.local_side());
        for army in [book.last.mine.0, book.last.theirs.0] {
            army.troops.iter().for_each(|&n| c.i16(n as i16));
        }
    });
    out.end_section();
}

pub(super) fn decode(input: &mut Reader<'_>, game: &mut Game, version: u32) -> Result<(), CodecError> {
    let start = if version < SINCE {
        running(game).map(as_it_stands)
    } else {
        input.option(|r| {
            let at = r.position();
            let side = r.u8()?;
            if side != SIDE_A && side != SIDE_B {
                return Err(CodecError::BadTag { tag: side, expected: "skirmish side", at });
            }
            Ok((side, troops(r)?, troops(r)?))
        })?
    };
    if let Some((side, mine, theirs)) = start {
        let realms = (game.player, skirmish_opponent(game.player));
        game.battle_master.begin(realms, side, Snapshot::of(mine), Snapshot::of(theirs));
    }
    Ok(())
}

/// `g_units` `+0x16C`: `i16` counts.
fn troops(input: &mut Reader<'_>) -> Result<[i32; COLUMNS], CodecError> {
    let mut out = [0; COLUMNS];
    for n in &mut out {
        *n = i32::from(input.i16()?);
    }
    Ok(out)
}

/// [D] ours: a save before [`SINCE`] holds neither starting army, so its sheet counts from the men
/// standing in it.
fn as_it_stands(b: &LiveBattle) -> (Side, [i32; COLUMNS], [i32; COLUMNS]) {
    let mine = b.runner.sim.figures.iter().find(|f| f.owner == b.owner);
    let side = mine.map_or(SIDE_A, |f| f.side);
    let other = if side == SIDE_A { SIDE_B } else { SIDE_A };
    let standing = |side| {
        let men = b.runner.survivors(side);
        std::array::from_fn(|i| men[i] as i32)
    };
    (side, standing(side), standing(other))
}
