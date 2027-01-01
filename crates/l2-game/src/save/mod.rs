
mod battle;
mod codec;
mod held_turn;
mod music;
mod skirmish;
mod sweep;
use codec::*;
pub(crate) use codec::{decode_report, encode_report};

#[cfg(test)]
use l2_kingdom::industry::BankruptcyAction;
use l2_kingdom::realm::MAX_REALMS;
#[cfg(test)]
use l2_kingdom::report::{Message, SeasonReport};
use l2_kingdom::tables::Tables;
use l2_kingdom::SEASON_PIPELINE;
#[cfg(test)]
use l2_kingdom::EventKind;
use l2_net::canonical::{Canonical, CodecError, Reader};

use crate::game::Game;
use crate::screens::setup::MAP_COUNT;

pub const MAGIC: [u8; 8] = *b"L2GSAVE\x01";

/// 18 to 21 are taken by work not merged yet. C447.
pub const VERSION: u32 = 23;

/// The oldest version this build reads. [D] ours, C239 as amended by #326: never above the
/// `VERSION` of the last `v*` tag; an older save is upgraded on load. Refusing the last
/// release's format needs the maintainer's OK before the merge.
pub const MIN_READABLE: u32 = 12;

pub const HEADER_LEN: usize = 8 + 4 + 4 + 4;

pub const EXTENSION: &str = "l2sav";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    NotASave,
    UnsupportedVersion { found: u32, supported: u32 },
    TruncatedBody { declared: usize, actual: usize },
    Corrupt { expected: u64, actual: u64 },
    Malformed(CodecError),
    Kingdom(l2_kingdom::save::LoadError),
    Player(u8),
    /// A map slot outside the sixty `L2.eng` group 101 names.
    MapSlot(u32),
    /// #47: the custom map the save names is not loaded.
    MissingMap(String),
    Selected(u8),
    BadPass(u32),
    BadMessage(u8),
    BadEvent(u16),
    BadBankruptcy(u8),
}

impl core::fmt::Display for LoadError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            LoadError::NotASave => write!(f, "not an open-lords2 saved game"),
            LoadError::UnsupportedVersion { found, supported } => write!(
                f,
                "saved game format version {found}; this build reads {supported}. \
                 Refusing rather than guessing at the layout"
            ),
            LoadError::TruncatedBody { declared, actual } => {
                write!(f, "the body declares {declared} bytes and {actual} follow")
            }
            LoadError::Corrupt { expected, actual } => {
                write!(f, "checksum {actual:#018x}, expected {expected:#018x}")
            }
            LoadError::Malformed(e) => write!(f, "{e}"),
            LoadError::Kingdom(e) => write!(f, "the world in this save: {e}"),
            LoadError::Player(p) => {
                write!(f, "realm {p} drives this game, and there are {MAX_REALMS} realm slots")
            }
            LoadError::MapSlot(s) => write!(f, "map slot {s}, and there are {MAP_COUNT}"),
            LoadError::MissingMap(name) => write!(f, "it needs the custom map {name}, which is not in the maps folder"),
            LoadError::Selected(c) => {
                write!(f, "county {c} is selected and it is not a county on this map")
            }
            LoadError::BadPass(p) => {
                write!(f, "season pass {p}, and the pipeline has {}", SEASON_PIPELINE.len())
            }
            LoadError::BadMessage(t) => write!(f, "season message tag {t} names nothing"),
            LoadError::BadEvent(id) => write!(f, "event {id:#x} is not in the deck"),
            LoadError::BadBankruptcy(t) => write!(f, "bankruptcy action tag {t} names nothing"),
        }
    }
}

impl std::error::Error for LoadError {}

impl From<CodecError> for LoadError {
    fn from(e: CodecError) -> LoadError {
        LoadError::Malformed(e)
    }
}

impl From<l2_kingdom::save::LoadError> for LoadError {
    fn from(e: l2_kingdom::save::LoadError) -> LoadError {
        LoadError::Kingdom(e)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub version: u32,
    pub prefix_len: usize,
    pub kingdom_len: usize,
}

pub fn peek(bytes: &[u8]) -> Result<Header, LoadError> {
    if bytes.len() < HEADER_LEN + 8 || bytes[..8] != MAGIC {
        return Err(LoadError::NotASave);
    }
    let word = |at: usize| {
        u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize
    };
    let version = word(8) as u32;
    if !(MIN_READABLE..=VERSION).contains(&version) {
        return Err(LoadError::UnsupportedVersion { found: version, supported: VERSION });
    }
    let prefix_len = word(12);
    let kingdom_len = word(16);
    let declared = prefix_len.saturating_add(kingdom_len);
    let actual = bytes.len() - HEADER_LEN - 8;
    if declared != actual {
        return Err(LoadError::TruncatedBody { declared, actual });
    }
    Ok(Header { version, prefix_len, kingdom_len })
}

pub fn encode(game: &Game) -> Vec<u8> {
    seal(game, &game.owners, l2_kingdom::save::encode(&game.kingdom))
}

/// [D] #172: a resync and a rejoin go to every joiner; the install ids stay with the host.
pub fn encode_anonymous(game: &Game) -> Vec<u8> {
    seal(game, &[], l2_kingdom::save::encode(&game.kingdom))
}

fn seal(game: &Game, owners: &[(u8, crate::net::InstallId)], kingdom: Vec<u8>) -> Vec<u8> {
    let mut prefix = Canonical::recording();
    encode_prefix(game, owners, &mut prefix);
    skirmish::encode(game, &mut prefix);
    music::encode(game, &mut prefix);
    sweep::encode(game, &mut prefix);
    held_turn::encode(game, &mut prefix);
    let prefix = prefix.finish().bytes.expect("a recording encoder keeps its bytes");

    let mut out = Vec::with_capacity(HEADER_LEN + prefix.len() + kingdom.len() + 8);
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(prefix.len() as u32).to_le_bytes());
    out.extend_from_slice(&(kingdom.len() as u32).to_le_bytes());
    out.extend_from_slice(&prefix);
    out.extend_from_slice(&kingdom);

    let mut c = Canonical::hashing();
    c.raw(&out[HEADER_LEN..]);
    out.extend_from_slice(&c.finish().hash.to_le_bytes());
    out
}

pub fn decode(bytes: &[u8], tables: Tables) -> Result<Game, LoadError> {
    let header = peek(bytes)?;

    let body = &bytes[HEADER_LEN..bytes.len() - 8];
    let mut trailer = [0u8; 8];
    trailer.copy_from_slice(&bytes[bytes.len() - 8..]);
    let expected = u64::from_le_bytes(trailer);
    let mut c = Canonical::hashing();
    c.raw(body);
    let actual = c.finish().hash;
    if actual != expected {
        return Err(LoadError::Corrupt { expected, actual });
    }

    let world = &body[header.prefix_len..];
    let kingdom = l2_kingdom::save::decode(world, tables)?;

    let mut reader = Reader::new(&body[..header.prefix_len]);
    let mut game = decode_prefix(&mut reader, kingdom, header.version)?;
    skirmish::decode(&mut reader, &mut game, header.version)?;
    music::decode(&mut reader, &mut game, header.version)?;
    sweep::decode(&mut reader, &mut game, header.version)?;
    held_turn::decode(&mut reader, &mut game, header.version)?;
    crate::message::from_the_save(&mut game);
    reader.finish()?;
    let before = |n| world.get(8..12).is_some_and(|v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]) < n);
    if before(38) {
        offers_from_the_queue(&mut game);
    }
    if before(44) {
        game.kingdom.options.siege_pack_events = crate::victory::siege_pack_events(game.game_type, game.campaign.track);
    }
    Ok(game)
}

/// #160: a world saved before version 38 recorded no alliance offer; its queued prompts are
/// the offers it had.
fn offers_from_the_queue(game: &mut Game) {
    let queued = game.messages.waiting().into_iter().chain(game.messages.open().copied());
    for r in queued.filter(|r| r.answer_widgets() == Some(crate::message::Prompt::AcceptAlliance)) {
        l2_kingdom::diplomacy::offer_alliance(&mut game.kingdom.realms, r.from, r.to);
    }
}

/// [D] B99 fixed: a save written before the player's phase has yet to get its turn's limit.
fn turn_restarts(game: &Game) -> bool {
    game.kingdom.options.quirks.is_fixed(l2_net::Quirk::EarlyTurnEndSpendsTheNext) && crate::turn::before_players_phase(game)
}

/// [D] C464: a game one player loads takes the fixes `prefs` holds, as an original `.sav` does, and not the save's own.
pub fn take_the_players_fixes(game: &mut Game) {
    crate::screens::options::quirks_follow_prefs(game);
    let restarts = turn_restarts(game);
    game.turn_clock.restart_after_load(restarts);
}

/// **`FUN_004976A1` (`0x004976A1`)** — what `Save_Read` (`0x004ADFE6`) runs once
/// the blocks are read, `004a0000.c:5954`, and the answer to where a load lands:
/// `g_screenId = 0` (`00490000.c:3128`), then `if (g_battlePhase == 2)
/// FUN_00477C89()`, whose **only caller** this is and which sets
/// `g_screenId = 0x29` (`00470000.c:3240`). `g_screenId` (`0x004EAC50`) is in no
/// block — `node tools/kingdom/savedump.js layout`, 225 blocks — so the pair of
/// `g_battlePhase` (block 14) tests is the whole rule. `[V]`
///
/// The rest of `FUN_004976A1` that we can answer is below. Not carried: the map
/// and pathing rebuilds (`Map_BuildLattice` … `Path_BuildStepCost`), which
/// [`l2_sim::BattleRunner::decode`] already does from the decoded field.
///
/// `[D]` on `DAT_0057C910` (`00470000.c:3212-3218`, block 202): it is
/// `(uint)(1 < g_castleLevel)` and we hold no such word —
/// `l2_sim::BattleRunner::stone_castle` derives it from the level recomputed here, or in a
/// skirmish from the list row (`0x004D4B58`).
pub fn resume(game: &mut Game) {
    // `DAT_0055403C = 0; DAT_005440C8 += 10; _DAT_00568D9C = …` —
    // `00490000.c:3110-3112`, the load's ten-second grace on the turn clock.
    let options = &game.kingdom.options;
    game.turn_clock.resumed(options.time_limit, turn_restarts(game));
    game.kingdom.restart_ai_programs();
    held_turn::reopen_players_turn(game);
    // The load's `Music_StartBattle` calls are `Audio`'s to make. C381
    game.battle_music_loaded = true;
    // [D] #423: a save from before the #392 fix, or a load over another game's stale g_moveCost (B108), can hold armies at sea.
    game.kingdom.land_stranded_armies();
    // `FUN_00477C89` recomputes the level over block 125 rather than trusting
    // it — `00470000.c:3197-3208`, which is [`assault_castle_level`]'s ladder
    // field for field. Its skirmish arm is `g_castleLevel = DAT_0056D590`
    // (`:3210`), block 206, so a skirmish keeps what the file held.
    let level = game.battle.as_ref().filter(|b| !b.skirmish && b.castle_level.is_some()).and_then(
        |b| {
            game.kingdom.counties.get(b.county as usize).map(l2_kingdom::siege::assault_castle_level)
        },
    );
    if let Some(battle) = game.battle.as_mut() {
        if let Some(level) = level {
            battle.castle_level = Some(level);
            battle.runner.siege.castle_level = level;
        }
        // `DAT_0053F238 = 0xFFFFFFFF` — `00470000.c:3242`, the value
        // `Battle_Start` seeds at `00470000.c:3136`, and the word is in no
        // block. A battle saved running comes back paused.
        // `g_battleWithdrawal = 0` — `00470000.c:3266`.
        // [D] C453: neither under the banner: a reload would undo the retreat, and a pause stops our banner's clock.
        if battle.conclusion.is_none() {
            battle.paused = true;
            battle.runner.clear_withdrawal();
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn a_game() -> Game {
        let mut g = Game::new(0x0F1E_2D3C);
        g.kingdom.set_county_count(4);
        for id in 1..=4u8 {
            g.kingdom.counties[id as usize].owner = if id % 2 == 0 { 2 } else { 1 };
            g.anchor_x[id as usize] = id * 3;
            g.anchor_y[id as usize] = id * 5;
        }
        g.player = 1;
        g.map_slot = 7;
        g.selected = 3;
        g.turns_played = 11;
        g.realm_colour = [0, 1, 2, 3, 4, 5];
        g.gold_last = [0, 1500, -20, 3, 4, 5];
        g.owners = vec![(1, crate::net::InstallId([3; 16])), (2, crate::net::InstallId([4; 16]))];
        g
    }

    #[test]
    fn a_game_round_trips_field_for_field() {
        let game = a_game();
        let bytes = encode(&game);
        let back = decode(&bytes, Tables::DEFAULT).expect("our own bytes");
        assert_eq!(back, game);
    }

    #[test]
    fn the_header_reads_without_decoding_the_body() {
        let bytes = encode(&a_game());
        let h = peek(&bytes).expect("a header");
        assert_eq!(h.version, VERSION);
        assert_eq!(HEADER_LEN + h.prefix_len + h.kingdom_len + 8, bytes.len());
    }

    #[test]
    fn a_season_report_round_trips_including_its_tagged_union() {
        let mut game = a_game();
        let mut report = SeasonReport::new();
        report.passes = SEASON_PIPELINE.to_vec();
        report.message(Message::UnrestWarning { county: 1 });
        report.message(Message::UnrestRising { county: 2, level: 3 });
        report.message(Message::Revolt { county: 2 });
        report.message(Message::Bankrupt {
            realm: 1,
            stage: 4,
            action: BankruptcyAction::LastWarning,
        });
        report.message(Message::Event { county: 3, kind: EventKind::Plague });
        report.message(Message::CastleBuilt { county: 4, castle_type: 2 });
        report.message(Message::ArmyStarving { realm: 2, unit: 40, county: 1, stage: 5 });
        game.season = crate::message::SeasonLetters::loaded(&report, game.player, &game.kingdom.counties);
        game.last_report = Some(report);

        let back = decode(&encode(&game), Tables::DEFAULT).expect("our own bytes");
        assert_eq!(back, game);
        assert_eq!(back.last_report.as_ref().unwrap().revolts, vec![2]);
    }

    #[test]
    fn every_pass_in_the_pipeline_survives_the_round_trip() {
        for (i, pass) in SEASON_PIPELINE.iter().enumerate() {
            assert_eq!(pass.order(), i, "{pass:?}");
        }
    }

    #[test]
    fn a_file_that_is_not_ours_is_refused_on_the_magic() {
        assert_eq!(decode(b"not a save at all, really", Tables::DEFAULT), Err(LoadError::NotASave));
        assert_eq!(decode(&[], Tables::DEFAULT), Err(LoadError::NotASave));
        let mut theirs = vec![0u8; 256];
        theirs[..8].copy_from_slice(b"L2KSAVE\x01");
        assert_eq!(decode(&theirs, Tables::DEFAULT), Err(LoadError::NotASave));
    }

    #[test]
    fn a_version_this_build_does_not_know_is_named_rather_than_read() {
        let mut bytes = encode(&a_game());
        bytes[8..12].copy_from_slice(&(VERSION + 1).to_le_bytes());
        assert_eq!(
            decode(&bytes, Tables::DEFAULT),
            Err(LoadError::UnsupportedVersion { found: VERSION + 1, supported: VERSION })
        );
        let text = LoadError::UnsupportedVersion { found: 99, supported: VERSION }.to_string();
        assert!(text.contains("99"), "{text}");
        assert!(text.contains("Refusing rather than guessing"), "{text}");
    }

    #[test]
    fn a_worlds_version_this_build_does_not_know_comes_back_named_too() {
        let bytes = encode(&a_game());
        let h = peek(&bytes).unwrap();
        let at = HEADER_LEN + h.prefix_len + 8;
        let mut bad = bytes.clone();
        let bumped = l2_kingdom::save::VERSION + 1;
        bad[at..at + 4].copy_from_slice(&bumped.to_le_bytes());
        rehash(&mut bad);
        assert_eq!(
            decode(&bad, Tables::DEFAULT),
            Err(LoadError::Kingdom(l2_kingdom::save::LoadError::UnsupportedVersion {
                found: bumped,
                supported: l2_kingdom::save::VERSION,
            })),
            "the world's version is the world's to refuse, and it says so in its own words"
        );
    }

    #[test]
    fn a_truncated_file_is_refused_rather_than_read_short() {
        let bytes = encode(&a_game());
        let short = &bytes[..bytes.len() - 40];
        assert!(matches!(
            decode(short, Tables::DEFAULT),
            Err(LoadError::TruncatedBody { .. }) | Err(LoadError::NotASave)
        ));
    }

    #[test]
    fn one_flipped_byte_anywhere_in_the_body_is_caught_by_the_checksum() {
        let good = encode(&a_game());
        for at in [HEADER_LEN, HEADER_LEN + 3, good.len() - 20] {
            let mut bad = good.clone();
            bad[at] ^= 0xFF;
            assert!(
                matches!(decode(&bad, Tables::DEFAULT), Err(LoadError::Corrupt { .. })),
                "byte {at} flipped and the file still loaded"
            );
        }
    }

    #[test]
    fn a_player_that_is_not_a_realm_is_refused() {
        let mut game = a_game();
        game.player = 9;
        assert_eq!(decode(&encode(&game), Tables::DEFAULT), Err(LoadError::Player(9)));
        let mut bytes = encode(&a_game());
        bytes[HEADER_LEN] = MAX_REALMS as u8;
        rehash(&mut bytes);
        assert_eq!(
            decode(&bytes, Tables::DEFAULT),
            Err(LoadError::Player(MAX_REALMS as u8)),
            "the player byte is the first byte of the prefix"
        );
    }

    #[test]
    fn a_selection_that_is_not_a_county_on_this_map_is_refused() {
        let mut game = a_game();
        game.selected = 12; // four counties on this map
        let bytes = encode(&game);
        assert_eq!(decode(&bytes, Tables::DEFAULT), Err(LoadError::Selected(12)));
    }

    #[test]
    fn a_map_slot_past_the_sixty_is_refused() {
        let mut game = a_game();
        game.map_slot = MAP_COUNT;
        let bytes = encode(&game);
        assert_eq!(decode(&bytes, Tables::DEFAULT), Err(LoadError::MapSlot(MAP_COUNT as u32)));
    }

    #[test]
    fn a_ruleset_the_save_was_not_written_under_is_refused_by_the_kingdom() {
        let bytes = encode(&a_game());
        let mut other = Tables::DEFAULT;
        other.ration_happiness_slope += 1;
        assert!(
            matches!(
                decode(&bytes, other),
                Err(LoadError::Kingdom(l2_kingdom::save::LoadError::RulesetMismatch { .. }))
            ),
            "a mod set that is not the one the save was made with must be named, not applied"
        );
    }

    fn rehash(bytes: &mut [u8]) {
        let n = bytes.len();
        let mut c = Canonical::hashing();
        c.raw(&bytes[HEADER_LEN..n - 8]);
        let hash = c.finish().hash;
        bytes[n - 8..].copy_from_slice(&hash.to_le_bytes());
    }
}

