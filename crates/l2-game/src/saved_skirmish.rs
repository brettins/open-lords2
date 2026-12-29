//! An original save taken inside a skirmish: `DAT_0057A0F0` (`0x0057A0F0`, block 201) set. C368, #545.
//!
//! Of the campaign only the field playlist and `g_season` (`0x0057C934`) are read, the season for `UnitOrder_FieldFoot` (`0x0048ACD2`).
//! It is `.bss` and only `Game_NewGame` (`0x00497CED`) and `Season_Advance` (`0x00448440`) write it, so a
//! skirmish saved before any campaign holds season 0, which `Scenario::from_save` refuses `[V]`. No map
//! follows: the battle ends on the ratings sheet (`Battle_CheckOutcome` `0x00477DFC`), then the skirmish page. `[V]`

use l2_formats::save::{Save, SaveError, REALM_RECORDS, UNIT_RECORDS};
use l2_kingdom::kingdom::BattleMarkers;
use l2_kingdom::tables::Tables;
use l2_scenario::ImportError;
use l2_sim::runner::{blank_field, Muster};
use l2_sim::terrain::ALL_UNWRITTEN;
use l2_sim::{Battlefield, CastleTables, SIDE_A, SIDE_B};

use crate::battlefield::LiveBattle;
use crate::game::Game;
use crate::saved_battle::{lay_over, saved_playlist, saved_selectors, ARMY_A, ARMY_B, BATTLE_PHASE, CHOICE_OWNER, IS_SIEGE};
use crate::scenario::{Error, SEED};
use crate::screens::ratings::Snapshot;
use crate::screens::setup::skirmish::muster;

const SKIRMISH: u32 = 0x0057_A0F0;
/// Category and list row, blocks 203 and 206.
const KIND: u32 = 0x0053_E91C;
const ROW: u32 = 0x0056_D590;
/// The local player's record, the foe's record and the foe's realm: blocks 213 to 215.
const LOCAL_ARMY: u32 = 0x0055_3EFC;
const FOE_ARMY: u32 = 0x0055_3F34;
const FOE: u32 = 0x0056_D5CC;
/// `DAT_00544050` and `g_rallyWaypoints`, blocks 90 and 91: `(x, y)` pairs of `i32`.
const ENEMY_END: u32 = 0x0054_4050;
const RALLY_POINTS: u32 = 0x0052_2D30;

/// `g_aiCommitCounter`, `g_aiRallyX`, `g_aiRallyY`, `g_aiRallyRequest`, `g_aiEngagementCount`: blocks 186 to 189, 192.
const COMMITS: u32 = 0x0055_3070;
const RALLY_X: u32 = 0x0052_2F70;
const RALLY_Y: u32 = 0x0052_2F74;
const RALLY_REQUEST: u32 = 0x0056_D89C;
const ENGAGEMENTS: u32 = 0x0055_3F28;

/// `None` when the save is not of a skirmish in progress: `Game_StartTurnClock` (`0x004976A1`) tests `g_battlePhase == 2`.
pub fn resume(save: &Save, tables: Tables) -> Result<Option<Game>, Error> {
    if save.i32_at(SKIRMISH)? == 0 || save.i32_at(BATTLE_PHASE)? != 2 {
        return Ok(None);
    }
    let local = save.globals()?.local_player;
    if !(1..REALM_RECORDS as i32).contains(&local) {
        return Err(ImportError::LocalPlayer(local).into());
    }
    let mut game = Game::new(SEED);
    game.kingdom.tables = tables;
    game.player = local as u8;
    // g_realms 0x0057BF00, as Skirmish_SetupEnemyLord 0x0042BA40 set them [V].
    for (realm, saved) in game.kingdom.realms.iter_mut().zip(save.realms()?) {
        (realm.lord, realm.shield_index) = (saved.lord, saved.shield_index);
        (realm.is_human, realm.strength) = (saved.is_human, saved.strength);
    }
    game.kingdom.campaign.battle_markers = markers(save)?;
    // Battlefield_BuildRandom 0x0047AAA3 bumps the cursor only with DAT_0057A0F0 clear [V].
    if let Some(playlist) = saved_playlist(save, true) {
        game.kingdom.campaign.field_playlist = playlist;
    }

    if let Some(pair) = saved_selectors(save) {
        game.kingdom.campaign.battle_selectors = pair;
    }

    let row = save.i32_at(ROW)?.clamp(0, u8::MAX.into()) as u8;
    // Battle_EnterScreen 0x00477C89: `g_castleLevel = DAT_0056D590` [V].
    let level = (save.i32_at(IS_SIEGE)? != 0).then_some(row);
    let (field, castle) = ground(save, row, level, &game.kingdom.campaign.battle_markers)?;
    let (a, b) = (index(save, ARMY_A)?, index(save, ARMY_B)?);
    let (att, def) = (save.unit(a)?, save.unit(b)?);
    let (att_troops, def_troops) = (muster(&att.troops), muster(&def.troops));
    let armies = (
        Muster { troops: &att_troops, owner: att.owner, human: att.owner_is_human, mercenaries: None },
        Muster { troops: &def_troops, owner: def.owner, human: def.owner_is_human, mercenaries: None },
    );
    let session = l2_sim::Session { resumed: true, ..crate::setup::skirmish_session(&game) };
    let mut runner =
        crate::engagement::begin_skirmish(&mut game, field, castle.as_ref(), SEED, armies, level, session);
    // Battle_EnterScreen 0x00477C89 resets none of these [V]. C368 names what is not carried.
    let ai = &mut runner.ai;
    ai.season = save.globals()?.season as u8;
    (ai.commit_counter, ai.engagement_count) = (save.i32_at(COMMITS)?, save.i32_at(ENGAGEMENTS)?);
    ai.rally_request = save.i32_at(RALLY_REQUEST)? != 0;
    (ai.rally_x, ai.rally_y) = (save.i32_at(RALLY_X)?, save.i32_at(RALLY_Y)?);
    lay_over(save, &mut runner);

    // FUN_0042C5AD 0x0042C5AD copied records 1 and 2 to 3 and 4; Battle_WeighArmies 0x0042C64F reads them
    // at `DAT_00553EFC + 2` and `DAT_00553F34 + 2` [V].
    let (mine, theirs) = (index(save, LOCAL_ARMY)?, index(save, FOE_ARMY)?);
    let before = |record: usize| -> Result<Snapshot, SaveError> {
        let troops = save.unit(record + 2)?.troops;
        Ok(Snapshot::of(std::array::from_fn(|i| troops[i].into())))
    };
    // Skirmish_SetupEnemyLord 0x0042BA40: record 2 is army B, the defender [V].
    let side = if mine == b { SIDE_A } else { SIDE_B };
    let foe = save.i32_at(FOE)?.clamp(1, REALM_RECORDS as i32 - 1) as u8;
    game.battle_master.begin((game.player, foe), side, before(mine)?, before(theirs)?);

    let choice_owner = save.u8_at(CHOICE_OWNER)?;
    let mut live = LiveBattle::new(runner, a, b, 0, level, game.player, choice_owner);
    live.skirmish = true;
    game.battle = Some(Box::new(live));
    Ok(Some(game))
}

fn index(save: &Save, va: u32) -> Result<usize, SaveError> {
    let n = save.i32_at(va)?;
    let out_of_range = SaveError::OutOfRange { index: n as usize, count: UNIT_RECORDS };
    usize::try_from(n).ok().filter(|&i| i < UNIT_RECORDS).ok_or(out_of_range)
}

/// The ground `Skirmish_BuildField` (`0x0042B9C4`) builds, keeping the save's marker tables.
fn ground(
    save: &Save,
    row: u8,
    level: Option<u8>,
    markers: &BattleMarkers,
) -> Result<(Battlefield, Option<CastleTables>), SaveError> {
    if let Some(level) = level {
        return Ok(crate::castle::skirmish_field(level));
    }
    let kind = save.i32_at(KIND)?;
    let mut field = if kind == 3 {
        // [D] No block names the `.skr` file. The cells come from the save; the homes are the rally
        // waypoints Battlefield_BuildFromSkr 0x0047B8B2 puts on each side's own marker [V].
        let mut f = blank_field();
        (f.home_side0, f.home_side4) = (markers.1[0][0][0], markers.1[1][0][0]);
        f
    } else {
        crate::batfield::skirmish_field(kind.clamp(0, 1) as usize, row.into(), SEED)
    };
    field.unwritten = ALL_UNWRITTEN;
    Ok((field, None))
}

fn markers(save: &Save) -> Result<BattleMarkers, SaveError> {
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
