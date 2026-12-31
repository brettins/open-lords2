//! `Battle_Start` (`0x004778A0`) with `DAT_0057A0F0` set, for *Go* and for a loaded save.

use l2_sim::runner::{BattleRunner, Muster};
use l2_sim::{Battlefield, CastleTables, Session};

use crate::game::Game;

/// `armies` is `g_battleArmyA` (side 4) then `g_battleArmyB` (side 0).
pub fn begin_skirmish(
    game: &mut Game,
    field: Battlefield,
    tables: Option<&CastleTables>,
    seed: u64,
    armies: (Muster, Muster),
    castle_level: Option<u8>,
    session: Session,
) -> BattleRunner {
    let session = Session { quirks: game.kingdom.options.quirks, ..session };
    let mut runner =
        BattleRunner::deploy_in_session(field, tables, seed, armies.0, armies.1, castle_level, session);
    super::rally_in(&game.kingdom, &mut runner);
    // Battle_Start 0x004778A0: the tables and selectors stay as this battle left them.
    let s = runner.session();
    game.kingdom.campaign.battle_selectors = (s.lane as u8, s.rally as u8);
    game.kingdom.campaign.battle_markers = s.markers;
    // `DAT_0057A0F0`: Battle_CheckOutcome's failed-assault arm reads `0x004D4A58`.
    runner.mark_skirmish();
    if tables.is_some() {
        runner.mark_skirmish_castle();
    }
    if castle_level.is_some() {
        // Battlefield_BuildCastle 0x0047C4BA:5344, after the skirmish seeds; the county is
        // the last campaign battle's.
        let county = game.kingdom.campaign.battle_county;
        super::restore_last_siege(&mut game.kingdom, county, &mut runner);
    }
    runner
}
