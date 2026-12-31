
use l2_formats::maps::{MapSlot, PLANE_DIM};
use l2_formats::save::Save;
use l2_kingdom::phase::Phase;
use l2_kingdom::tables::Tables;
use l2_mods::vfs::Vfs;
use l2_kingdom::realm::MAX_REALMS;
use l2_scenario::newgame::{MapError, NewGame};
use l2_scenario::{ImportError, Scenario};

use crate::game::Game;
use crate::saved_battle::BATTLE_PHASE;

pub const EXECUTABLE: &str = "Lords2.exe";
pub const SAVE: &str = "lastturn.sav";
/// `g_selectedCounty` [V] docs/symbols.md.
const SELECTED_COUNTY: u32 = 0x0057_C93C;

/// `g_scenarioIndex` (`0x0053F034`), and it **is the map slot**, 0..=59.
///
/// `docs/formats/maps.md` says its low two bits select the tile set's season
/// variant and the rest selects the slot, and that is wrong — see
/// `docs/screens.md` §3.1. Three readings settle it: `Map_LoadLattice(slot)`
/// seeks `slot * 0x80C1`, which is the whole slot stride; `Gfx_LoadCountyMode`
/// takes the season from `g_season`, a separate global; and
/// `Eng_DrawString(101, g_scenarioIndex, …)` indexes `L2.eng` group 101, whose
/// 60 strings name slots 0..=59 one for one.
const SCENARIO_INDEX: u32 = l2_formats::save::SCENARIO_INDEX;

/// `g_realms` and its record stride, so the realm colour byte at `+0x0A` can be
/// read without teaching `l2-formats::save::Realm` about presentation.
const REALM_BASE: u32 = l2_formats::save::REALM_BASE;
const REALM_STRIDE: u32 = l2_formats::save::REALM_STRIDE as u32;
const REALM_COLOUR: u32 = 0x0A;

/// **Ours, not the original's, and it could not be otherwise.** The original
/// draws from two 31-bit LFSRs (`FUN_00404A46`), saved in blocks 18 and 19, and
/// `l2-kingdom` draws from `l2_net::Pcg32`, which
/// is a different generator with a different value stream. So the weather and
/// the event deck will not follow the original's from this save; everything
/// that does not draw a random number will.
pub const SEED: u64 = 0x0001_0D52;

/// **The seed *Start* deals a new game from**, and one fixed value is wrong.
/// `PlayerStart_Shuffle` (`0x00497E65`) runs off the live LFSR state, which at
/// `Game_NewGame` depends on every draw since process start, so the original
/// re-rolls the realm→county deal every game; `NetCmd_WriteStartGame`
/// (`0x00441905`) is the multiplayer half — its reader seeds `g_randStateA/B`
/// off the wire, so the seed still arrives as a parameter (`docs/netcode.md`
/// D-3a).
///
/// [`Assets::wall_clock`] is `None` everywhere but `main`'s own sampler, so
/// tests and the title-page world keep [`SEED`].
///
/// [`Assets::wall_clock`]: crate::game::Assets::wall_clock
/// A network game's seed is `Start.seed` and the clock never reaches it (D-5).
pub fn new_game_seed(wall_clock: Option<i64>, start: Option<&l2_net::Start>) -> u64 {
    match (start, wall_clock) {
        (Some(s), _) => s.seed,
        (None, Some(t)) => SEED ^ t as u64,
        (None, None) => SEED,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Missing { name: String, detail: String },
    Import(ImportError),
    Save(l2_formats::SaveError),
    Map(MapError),
    /// A save block holding what the original never writes there.
    Value { what: &'static str, value: i32 },
    /// `g_battlePhase` 2 over armies no battle can be raised from.
    Battle,
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Error::Missing { name, detail } => write!(f, "{name}: {detail}"),
            Error::Import(e) => write!(f, "{e}"),
            Error::Save(e) => write!(f, "{e}"),
            Error::Map(e) => write!(f, "{e}"),
            Error::Value { what, value } => write!(f, "{value} is no {what}"),
            Error::Battle => write!(f, "the battle it was saved in cannot be rebuilt"),
        }
    }
}

impl std::error::Error for Error {}

impl From<ImportError> for Error {
    fn from(e: ImportError) -> Error {
        Error::Import(e)
    }
}

impl From<l2_formats::SaveError> for Error {
    fn from(e: l2_formats::SaveError) -> Error {
        Error::Save(e)
    }
}

pub fn load(vfs: &Vfs, tables: Tables) -> Result<Game, Error> {
    let exe = vfs
        .read(EXECUTABLE)
        .map_err(|e| Error::Missing { name: EXECUTABLE.into(), detail: e.to_string() })?;
    let bytes = vfs
        .read(SAVE)
        .map_err(|e| Error::Missing { name: SAVE.into(), detail: e.to_string() })?;
    let save = Save::open(&exe, &bytes)?;
    from_save(&save, tables)
}

pub fn from_save(save: &Save, tables: Tables) -> Result<Game, Error> {
    let mut game = match crate::saved_skirmish::resume(save, tables)? {
        Some(game) => game,
        None => campaign_from_save(save, tables)?,
    };
    if let Some(music) = crate::saved_battle::saved_music(save) {
        (game.battle_music, game.battle_music_loaded) = (music, true);
    }

    // Realm `+0x0A`, the colour byte, stored **raw**.
    //
    // It is not clamped here on purpose. `FUN_004171EE` clamps 0 up to 1 and
    // anything above 5 down to 5 at the point of use, and doing the same thing
    // here would hide a misread: if this offset were wrong the bytes would come
    // back zero and a clamp would quietly turn them into a plausible-looking
    // colour 1 for every realm. Raw, a wrong offset reads as zero and the test
    // that checks the five realms fly five different colours fails.
    for (id, slot) in game.realm_colour.iter_mut().enumerate() {
        let va = REALM_BASE + id as u32 * REALM_STRIDE + REALM_COLOUR;
        *slot = save.u8_at(va).unwrap_or(0);
    }

    // `g_saveBlocks[2] = {0x00553D50, 264}` is the six-slot player table and
    // the name is each slot's `+0x04` (`l2_formats::save::Player`, which also
    // says what the four bytes before it are). Nothing here read it, so a
    // loaded game had `Game::player_names` empty, and every screen that draws a
    // lord fell through `screens::message::lord_name` to `L2.eng` group 7 and
    // then to `REALM n`. `Realms_AssignLords` (`0x0049CAAA`) and
    // `Player_SetHuman` (`0x0049BAE9`) are what filled it before the save was
    // written; this is the reading half.
    //
    // **Nothing moves in the lockstep digest** — the digest is
    // `Canonical::hash_of(kingdom)` and this is on `Game`, beside
    // `realm_colour`, for exactly that reason. `docs/decisions.md` C198.
    for (id, slot) in game.player_names.iter_mut().enumerate() {
        if let Ok(p) = save.player(id) {
            *slot = crate::text::PlayerName::from_bytes(p.name);
        }
    }

    // DAT_0053F084, the battle-film column, is in the save blocks (siege-sieging.sav 1,
    // battle-during.sav 0; measured) and only App_WinMain's two inits zero it [V].
    game.films.battle = save.u8_at(0x0053_F084).unwrap_or(0) & 3;
    Ok(game)
}

fn campaign_from_save(save: &Save, tables: Tables) -> Result<Game, Error> {
    let scenario = Scenario::from_save(save)?;
    let mut game = Game::new(SEED);
    game.kingdom = scenario.kingdom_with_tables(SEED, tables);
    game.player = scenario.local_player;
    let slot = save.i32_at(SCENARIO_INDEX)?;
    // `L2.eng` group 101 names the sixty.
    game.map_slot = usize::try_from(slot).ok().filter(|&s| s < crate::screens::setup::MAP_COUNT).ok_or(Error::Value { what: "map", value: slot })?;

    for id in scenario.county_ids() {
        if let Some(c) = &scenario.counties[id] {
            game.anchor_x[id] = c.anchor.0;
            game.anchor_y[id] = c.anchor.1;
        }
    }
    for (id, realm) in game.kingdom.realms.iter().enumerate() {
        game.gold_last[id] = realm.gold;
    }

    // `l2_formats::save::Realm` did not read `+0x84 … +0xE3` at all, so every
    // load re-ran `Diplo_Init` -- right for the England turn-one fixture, where
    // nothing has moved, and wrong for every later save: a player who loaded a
    // mid-game file found the AI had forgotten every war.
    //
    // `docs/decisions.md` C83.

    // g_selectedCounty 0x0057C93C is in the save's blocks; Event_Post 0x00448D7E reads it the
    // first frame [V] siege-sieging.sav holds 4, and county 1's eventFired 1 stays unposted.
    // Save_Read 0x004ADFE6 004a0000.c:5941 copies it raw, no range test [V].
    if let Ok(c) = save.i32_at(SELECTED_COUNTY) {
        game.selected = c as u8;
    }

    // g_mapStartRow 0x005651B8, g_mapStartCol 0x005651B4: blocks 17, 16. [V] savedump layout
    if let (Ok(row), Ok(col)) = (save.i32_at(0x0056_51B8), save.i32_at(0x0056_51B4)) {
        game.loaded_view = Some((row, col));
    }
    // g_mapZoom 0x0057CB18, block 15; at 2 the saved row and column are the far view's, and the near one is not in the file [V] savedump layout
    if save.i32_at(0x0057_CB18).is_ok_and(|z| z == l2_view::campaign::FAR.id as i32) {
        game.loaded_far = true;
        game.map_zoom_far = true;
        // C320 [D]: the original keeps no near view in the file (`DAT_00543fbc`, `DAT_00543fc8` are in no block).
        game.loaded_far_view = game.loaded_view.take();
    }
    crate::saved_campaign::resume(save, &mut game)?;
    resume_turn(save, &mut game);
    // [D] C416: `FUN_004976A1` (`0x004976A1`) enters any battle; one we cannot rebuild is refused.
    if crate::saved_battle::resume(save, &mut game).is_none() && save.i32_at(BATTLE_PHASE)? == 2 {
        return Err(Error::Battle);
    }
    Ok(game)
}

/// `seed` decides one thing — which realm gets which start county, dealt by
/// `FUN_00497E65`. It is a parameter because a network
/// game's seed comes from the lobby and both peers must build the same world
/// from it (`docs/netcode.md`). The single-player path passes [`SEED`], so a
/// new game on a given map is reproducible today; a seed the player can see and
/// change is the lobby's to add.
pub fn new_game(
    assets: &crate::game::Assets,
    slot: usize,
    settings: &crate::setup::Settings,
    human_players: usize,
    shield: u8,
    seed: u64,
    tables: Tables,
) -> Result<Game, Error> {
    let mut people = [0; MAX_REALMS];
    people[1] = shield;
    build(assets, slot, settings, (human_players, &people, 1), false, seed, tables)
}

/// The world behind the title page.
pub fn title_world(
    assets: &crate::game::Assets,
    fixes: l2_kingdom::Quirks,
    tables: Tables,
) -> Result<Game, Error> {
    // Red, which is `FUN_004978AD`'s seed and what page 4 shows before anybody clicks.
    let mut game = new_game(assets, 0, &crate::setup::SetupOptions::new().commit(1, fixes), 1, 1, SEED, tables)?;
    // g_counties 0x0053F9B0 lies past .data's raw bytes (0x004E5A00), so every owner is 0 until
    // the first Game_NewGame and setup page 7's minimap tints nothing. [V] l2h 2026-12-02.
    for c in game.kingdom.counties.iter_mut() {
        c.owner = 0;
    }
    // g_moveCost 0x004F4080 is .bss: zero until the first Game_NewGame, and a first load keeps it. [D] B108, #392.
    game.kingdom.campaign.move_cost = l2_kingdom::kingdom::Campaign::unbuilt_move_cost();
    // g_season 0x0057C934 is .bss too, and a skirmish reads it (`UnitOrder_FieldFoot` 0x0048ACD2) [V]. #553
    game.kingdom.season = 0;
    Ok(game)
}

/// A world with several people in it: `people[realm]` is each one's shield,
/// 0 for a lord, and `local` is this machine's realm. `docs/netcode.md` D-3b.
pub fn new_seated_game(
    assets: &crate::game::Assets,
    slot: usize,
    settings: &crate::setup::Settings,
    people: &[u8; MAX_REALMS],
    local: u8,
    seed: u64,
    tables: Tables,
) -> Result<Game, Error> {
    let humans = people.iter().filter(|&&s| s != 0).count();
    build(assets, slot, settings, (humans, people, local), true, seed, tables)
}

fn build(
    assets: &crate::game::Assets,
    slot: usize,
    settings: &crate::setup::Settings,
    (human_players, people, local): (usize, &[u8; MAX_REALMS], u8),
    multiplayer: bool,
    seed: u64,
    tables: Tables,
) -> Result<Game, Error> {
    let map = assets.slot(slot).ok_or_else(|| Error::Missing {
        name: "L2_maps.dat".into(),
        detail: format!("has no slot {slot}"),
    })?;
    // `Setup_CommitOptions` keeps `DAT_0053F268 = nobles - humanPlayers`, so the
    // number of realms with a lord is that plus the people.
    let lords = (settings.ai_lords.max(0) as usize + human_players).clamp(1, MAX_REALMS - 1);
    let setup = NewGame {
        slot: assets.deal_index(slot),
        options: settings.kingdom_options(),
        lords,
        local_player: local,
        shield: people.get(local as usize).copied().unwrap_or(0),
        humans: *people,
        seed,
        campaign: settings.campaign,
        multiplayer,
    };
    let scenario = Scenario::from_map(&map, &setup).map_err(Error::Map)?;

    let mut game = Game::new(seed);
    game.kingdom = scenario.kingdom_with_tables(seed, tables);
    game.player = scenario.local_player;
    game.map_slot = slot;
    game.custom_map = assets.custom_map(slot).map(|c| c.map_ref());
    // Game_NewGame 0x00497CED 00490000.c:3385 `Move_BuildCostMap();`; Save_Read 0x004ADFE6 has none [V].
    game.kingdom.campaign.rebuild_move_cost();

    // `docs/decisions.md` C161.

    // `docs/decisions.md` C130.
    for (id, slot) in game.realm_colour.iter_mut().enumerate() {
        *slot = game.kingdom.realms.get(id).map(|r| r.shield_index).unwrap_or(0);
    }
    for id in scenario.county_ids() {
        if let Some(c) = &scenario.counties[id] {
            game.anchor_x[id] = c.anchor.0;
            game.anchor_y[id] = c.anchor.1;
        }
    }
    for (id, realm) in game.kingdom.realms.iter().enumerate() {
        game.gold_last[id] = realm.gold;
    }
    game.selected = game
        .kingdom
        .county_ids()
        .find(|&id| game.kingdom.counties[id].owner == game.player)
        .unwrap_or(0) as u8;
    Ok(game)
}

pub fn adjacency_from_map(map: &MapSlot<'_>, county_count: usize) -> Vec<Vec<u8>> {
    let n = county_count.min(16);
    let mut adjacent = vec![[false; 17]; 17];
    for y in 0..PLANE_DIM {
        for x in 0..PLANE_DIM {
            let c = map.county_at(x, y) as usize;
            if c < 1 || c > n {
                continue;
            }
            let mut consider = |nx: usize, ny: usize| {
                let o = map.county_at(nx, ny) as usize;
                if o >= 1 && o <= n && o != c {
                    adjacent[c][o] = true;
                }
            };
            if x + 1 < PLANE_DIM {
                consider(x + 1, y);
            }
            if x > 0 {
                consider(x - 1, y);
            }
            if y + 1 < PLANE_DIM {
                consider(x, y + 1);
            }
            if y > 0 {
                consider(x, y - 1);
            }
        }
    }
    (0..=16)
        .map(|id| {
            if id < 1 || id > n {
                return Vec::new();
            }
            (1..=n as u8).filter(|&o| adjacent[id][o as usize]).collect()
        })
        .collect()
}

/// Parks the turn machine where the file left it, as `Turn_Tick` (`0x0049A010`) resumes a loaded game [V].
fn resume_turn(save: &Save, game: &mut Game) {
    let Ok(g) = save.globals() else { return };
    let turn = l2_kingdom::phase::TurnMachine::resumed(g.turn_phase, g.turn_phase_step, g.ai_cursor);
    game.kingdom.turn = turn.clone();
    // `FUN_004976A1`, called by every `Save_Read` (`0x004ADFE6`), resets the AI programs whatever the phase [V]. #579.
    game.kingdom.restart_ai_programs();
    if turn.phase == Phase::ArmyMovement && turn.step >= 1 {
        crate::turn::resume_siege(game, g.siege_cursor.max(1) as usize);
    }
}
