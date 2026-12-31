//! What a campaign `.sav` holds outside its counties, realms, units and map: which game is being played,
//! the history graphs, the rankings, the letters waiting for a lord, and what the last battle left. C416.
//!
//! `Save_Read` (`0x004ADFE6`) copies every block back raw; each block here is one of `g_saveBlocks` `[V]`.

use l2_formats::save::Save;
use l2_kingdom::diplomacy::{InboxSlot, INBOX_SLOTS};
use l2_kingdom::county::MAX_COUNTIES;
use l2_kingdom::field_playlist::PLAYLIST_LEN;
use l2_kingdom::kingdom::{BattleMarkers, History, HistoryEntry};
use l2_kingdom::realm::MAX_REALMS;
use l2_kingdom::tables::{HISTORY_COUNTIES, HISTORY_SEASONS};
use l2_kingdom::victory::Ranking;

use crate::game::Game;
use crate::saved_battle::{saved_playlist, saved_selectors, COUNTY, CURSOR};
use crate::scenario::Error;
use crate::victory::{GameType, Track, CAMPAIGN_LENGTH};

/// `DAT_0055302C`, `g_campaignTrack` and `g_campaignMap`: blocks 197, 212 and 198.
const GAME_TYPE: u32 = 0x0055_302C;
const TRACK: u32 = 0x0053_F640;
const CAMPAIGN_MAP: u32 = 0x0053_F258;
/// `g_countyHistory`, `g_historyWrite`, `g_historyHead`, `g_historyLength`: blocks 10, 66, 67 and 68.
const HISTORY: u32 = 0x0056_D8C0;
const HISTORY_WRITE: u32 = 0x0055_300C;
const HISTORY_HEAD: u32 = 0x0056_8DA8;
const HISTORY_LENGTH: u32 = 0x0055_3F30;
/// `g_rankLeader`, `g_rankTrailer`, `g_opponentsRemaining`: blocks 151, 152 and 124.
const RANK_LEADER: u32 = 0x0055_3D24;
const RANK_TRAILER: u32 = 0x0052_2D90;
const OPPONENTS: u32 = 0x0056_D5D8;
/// `g_diploInbox`, `g_diploHelpPrice`, `g_diploHelpCounty`: blocks 146, 148 and 147.
const INBOX: u32 = 0x0053_F0F0;
const HELP_PRICE: u32 = 0x0056_7958;
const HELP_COUNTY: u32 = 0x0055_CE50;
/// `DAT_00544050` and `g_rallyWaypoints`, blocks 90 and 91: `(x, y)` pairs of `i32`.
const ENEMY_END: u32 = 0x0054_4050;
const RALLY_POINTS: u32 = 0x0052_2D30;
/// `g_aiRallyX`, `g_aiRallyY`, `g_aiRallyRequest`: blocks 187 to 189.
pub(crate) const RALLY_X: u32 = 0x0052_2F70;
pub(crate) const RALLY_Y: u32 = 0x0052_2F74;
pub(crate) const RALLY_REQUEST: u32 = 0x0056_D89C;

pub(crate) fn resume(save: &Save, game: &mut Game) -> Result<(), Error> {
    which_game(save, game)?;
    game.kingdom.history = history(save)?;
    // [D] `Save_Read` (`0x004ADFE6`) tests nothing; a damaged file is refused here, before it indexes a table.
    for realm in &game.kingdom.realms {
        in_range("ally", realm.ally.into(), MAX_REALMS)?;
        in_range("ally sought", realm.ally_candidate.into(), MAX_REALMS)?;
    }
    let ranked = |what, va| in_range(what, save.i32_at(va)?, MAX_REALMS);
    game.campaign.ranking = Ranking {
        leader: ranked("leader", RANK_LEADER)?,
        trailer: ranked("trailer", RANK_TRAILER)?,
        opponents_remaining: ranked("opponents", OPPONENTS)?,
        realms_in_play: game.kingdom.realms[1..].iter().filter(|r| r.in_play).count() as u8,
    };
    letters(save, game)?;
    let campaign = &mut game.kingdom.campaign;
    campaign.battle_markers = markers(save)?;
    campaign.ai_rally = (save.i32_at(RALLY_REQUEST)? != 0, save.i32_at(RALLY_X)?, save.i32_at(RALLY_Y)?);
    in_range("battlefield", save.i32_at(CURSOR)?, PLAYLIST_LEN)?;
    campaign.battle_county = battle_county(save)?;
    if let (Some(playlist), Some(pair)) = (saved_playlist(save, true), saved_selectors(save)) {
        (campaign.field_playlist, campaign.battle_selectors) = (playlist, pair);
    }
    Ok(())
}

pub(crate) fn battle_county(save: &Save) -> Result<u8, Error> {
    in_range("battle county", save.i32_at(COUNTY)?, MAX_COUNTIES)
}

fn in_range(what: &'static str, value: i32, len: usize) -> Result<u8, Error> {
    u8::try_from(value).ok().filter(|&v| usize::from(v) < len).ok_or(Error::Value { what, value })
}

/// `Setup_ChooseCampaign` (`0x00433461`) and `Campaign_LoadEntry` (`00490000.c:4663`): track 1 is table B. `[V]`
fn which_game(save: &Save, game: &mut Game) -> Result<(), Error> {
    let value = save.i32_at(GAME_TYPE)?;
    let kind = u8::try_from(value).ok().and_then(GameType::from_value);
    game.game_type = kind.ok_or(Error::Value { what: "game type", value })?;
    game.campaign.track = if save.i32_at(TRACK)? == 1 { Track::Second } else { Track::First };
    let value = save.i32_at(CAMPAIGN_MAP)?;
    let map = usize::try_from(value).ok().filter(|&m| m <= CAMPAIGN_LENGTH);
    game.campaign.map = map.ok_or(Error::Value { what: "campaign map", value })?;
    Ok(())
}

/// `History_Record` (`004a0000.c:6275`): 400 turns of sixteen 8-byte entries, population `+0x00`, happiness `+0x04`. `[V]`
fn history(save: &Save) -> Result<History, Error> {
    let entry = |turn: usize, county: usize| -> Result<HistoryEntry, Error> {
        let va = HISTORY + ((turn * HISTORY_COUNTIES + county) * 8) as u32;
        Ok(HistoryEntry { population: save.i32_at(va)?, happiness: save.i8_at(va + 4)? })
    };
    let mut entries = vec![[HistoryEntry::default(); HISTORY_COUNTIES]; HISTORY_SEASONS];
    for (turn, row) in entries.iter_mut().enumerate() {
        for (county, slot) in row.iter_mut().enumerate() {
            *slot = entry(turn, county)?;
        }
    }
    let [write, head, len] = [save.i32_at(HISTORY_WRITE)?, save.i32_at(HISTORY_HEAD)?, save.i32_at(HISTORY_LENGTH)?];
    History::restore(entries, write as usize, head as usize, len as usize).ok_or(Error::Value { what: "history cursor", value: write })
}

/// Six realms of five 8-byte slots; `Diplo_AnswerInbox` (`0x004A277D`) drains them at AI step 1. `[V]`
fn letters(save: &Save, game: &mut Game) -> Result<(), Error> {
    let d = &mut game.kingdom.diplomacy;
    for (realm, slots) in d.inbox.iter_mut().enumerate() {
        for (slot, letter) in slots.iter_mut().enumerate() {
            let va = INBOX + ((realm * INBOX_SLOTS + slot) * 8) as u32;
            let from = in_range("letter's sender", save.u8_at(va)?.into(), MAX_REALMS)?;
            *letter =
                InboxSlot { from, kind: save.u8_at(va + 1)?, county: save.u8_at(va + 2)?, gold: save.i32_at(va + 4)? };
        }
    }
    (d.help_price, d.help_county) = (save.i32_at(HELP_PRICE)?, in_range("help county", save.i32_at(HELP_COUNTY)?, MAX_COUNTIES)?);
    Ok(())
}

pub(crate) fn markers(save: &Save) -> Result<BattleMarkers, Error> {
    let mut out = BattleMarkers::default();
    let points = |va: u32| (0u32..).map(move |i| va + i * 8);
    for (p, va) in out.0.iter_mut().flatten().zip(points(ENEMY_END)) {
        *p = (save.i32_at(va)? as u8, save.i32_at(va + 4)? as u8);
    }
    for (p, va) in out.1.iter_mut().flatten().flatten().zip(points(RALLY_POINTS)) {
        *p = (save.i32_at(va)? as u8, save.i32_at(va + 4)? as u8);
    }
    Ok(out)
}
