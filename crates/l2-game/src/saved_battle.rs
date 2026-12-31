//! A save taken mid-battle resumes it. `Save_Read`'s last call, `FUN_004976A1`
//! (`0x004976A1`), is `if (g_battlePhase == 2) FUN_00477C89()` -> screen 0x29
//! (`00470000.c:3240`); the battle is the blocks `Save_Write` (`0x004ADE93`)
//! dumped with it. [V]

use l2_formats::save::{Save, SaveError};
use l2_kingdom::field_playlist::{FieldPlaylist, PLAYLIST_LEN};
use l2_sim::runner::{BattleRunner, FIELD_LEN, MEN_LEN};

use crate::battlefield::LiveBattle;
use crate::game::Game;

pub(crate) const BATTLE_PHASE: u32 = 0x0057_C8FC;
pub(crate) const ARMY_A: u32 = 0x0056_8210;
pub(crate) const ARMY_B: u32 = 0x0056_8218;
const COUNTY: u32 = 0x0056_822C;
pub(crate) const IS_SIEGE: u32 = 0x0053_E8FC;
const CASTLE_LEVEL: u32 = 0x0055_401C;
pub(crate) const CHOICE_OWNER: u32 = 0x0055_33D0;
const FIELD: u32 = 0x0054_40E0;
const PLAYLIST: u32 = 0x0057_CAE0;
const CURSOR: u32 = 0x0056_53F8;
const BUDGETS: u32 = 0x0055_3080;
const MEN: u32 = 0x0055_4480;
const LANE: u32 = 0x0056_D6B0;
const RALLY: u32 = 0x0053_F654;
/// `g_aiCommitCounter`, `g_aiRallyX`, `g_aiRallyY`, `g_aiRallyRequest`, `g_aiEngagementCount`: blocks 186 to 189, 192.
const COMMITS: u32 = 0x0055_3070;
const RALLY_X: u32 = 0x0052_2F70;
const RALLY_Y: u32 = 0x0052_2F74;
const RALLY_REQUEST: u32 = 0x0056_D89C;
const ENGAGEMENTS: u32 = 0x0055_3F28;

/// [V] Save_Read 0x004ADFE6 restores block 56 as saved and builds no field. [D] we re-run
/// Battle_Start, whose open-field Battlefield_BuildRandom 0x0047AAA3 bumps the cursor, so a
/// campaign open-field resume starts one back (wrapping at 0x2e as Sync_Rollback 0x0043F5C5 does); a
/// siege takes Battlefield_BuildCastle 0x0047C4BA, which never bumps, and keeps it.
pub(crate) fn saved_playlist(save: &Save, stays: bool) -> Option<FieldPlaylist> {
    let bytes = |va| -> Option<[u8; PLAYLIST_LEN]> { block(save, va, PLAYLIST_LEN).try_into().ok() };
    let cursor = usize::try_from(save.i32_at(CURSOR).ok()?).ok()?;
    let back = if stays { cursor } else if cursor < 1 { 0x2e } else { cursor - 1 };
    Some(FieldPlaylist::restore(bytes(PLAYLIST)?, back, bytes(BUDGETS)?))
}

fn block(save: &Save, va: u32, len: usize) -> Vec<u8> {
    (0..len as u32).map(|i| save.u8_at(va + i).unwrap_or(0)).collect()
}

/// `Battle_Start` (`0x004778A0`) again over the saved armies A (side 4) and B
/// (side 0), then the saved field and men laid over it. Returns the figures
/// whose troop agreed; `None` when the save holds no running battle.
/// [V] playlist, cursor and budgets are save blocks 178, 56, 191.
pub fn resume(save: &Save, game: &mut Game) -> Option<usize> {
    if save.i32_at(BATTLE_PHASE).ok()? != 2 {
        return None;
    }
    let attacker = usize::try_from(save.i32_at(ARMY_A).ok()?).ok()?;
    let defender = usize::try_from(save.i32_at(ARMY_B).ok()?).ok()?;
    let county = save.i32_at(COUNTY).ok()? as u8;
    let castle_level = (save.i32_at(IS_SIEGE).ok()? != 0)
        .then(|| save.i32_at(CASTLE_LEVEL).unwrap_or(0) as u8);
    let choice_owner = save.u8_at(CHOICE_OWNER).ok()?;
    game.kingdom.campaign.field_playlist = saved_playlist(save, castle_level.is_some())?;
    game.kingdom.campaign.battle_selectors = saved_selectors(save)?;
    let seed = crate::scenario::SEED;
    let mut runner = crate::engagement::resume_fight(&mut game.kingdom, attacker, defender, castle_level, seed)?;
    keep_ai(save, &mut runner.ai).ok()?;
    let agreed = lay_over(save, &mut runner);
    game.battle = Some(Box::new(LiveBattle::new(
        runner,
        attacker,
        defender,
        county,
        castle_level,
        game.player,
        choice_owner,
    )));
    Some(agreed)
}

/// Save blocks 195 and 196. `[V]` C381
pub(crate) fn saved_music(save: &Save) -> Option<crate::audio::track::BattleCycle> {
    let toggle = |va| Some((save.i32_at(va).ok()? != 0) as u8);
    Some(crate::audio::track::BattleCycle { field: toggle(0x0055_3D28)?, siege: toggle(0x0055_3540)? })
}

/// `g_battleApproachLane` and `g_battleRallyGroup`, blocks 92 and 93: the pair `Battle_Start`
/// (`0x004778A0`) already stepped, which it keeps to 0..3 and 0..1 [V].
pub(crate) fn saved_selectors(save: &Save) -> Option<(u8, u8)> {
    Some((save.i32_at(LANE).ok()? as u8 & 3, save.i32_at(RALLY).ok()? as u8 & 1))
}

/// `Battle_EnterScreen` (`0x00477C89`) resets none of these [V].
pub(crate) fn keep_ai(save: &Save, ai: &mut l2_sim::Ai) -> Result<(), SaveError> {
    (ai.commit_counter, ai.engagement_count) = (save.i32_at(COMMITS)?, save.i32_at(ENGAGEMENTS)?);
    ai.rally_request = save.i32_at(RALLY_REQUEST)? != 0;
    (ai.rally_x, ai.rally_y) = (save.i32_at(RALLY_X)?, save.i32_at(RALLY_Y)?);
    Ok(())
}

pub(crate) fn lay_over(save: &Save, runner: &mut BattleRunner) -> usize {
    runner.overlay_saved(&block(save, FIELD, FIELD_LEN), &block(save, MEN, MEN_LEN))
}
