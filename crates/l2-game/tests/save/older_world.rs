//! #160, C311, B295, #429, #515, C397, C455: kingdom saves 38 to 44 only append `alliance_offers`, `merge_targets`,
//! `ai_rally`, `dwellings`, `castle_ruins`, `castles_building` and `siege_pack_events`, so a version-37 save still loads.

use l2_game::message::{category, Record};
use l2_game::{save, Game};
use l2_kingdom::tables::Tables;
use l2_net::canonical::Canonical;

fn hash(body: &[u8]) -> [u8; 8] {
    let mut c = Canonical::hashing();
    c.raw(body);
    c.finish().hash.to_le_bytes()
}

/// The bytes a version-37 build wrote for this save: the world without its last seven sections,
/// `alliance_offers`, `merge_targets` (C311), `ai_rally` (B295, 9 bytes), `dwellings` (#429, 140
/// bytes with no `savedFrame` plane), `castle_ruins` (#515, 4 bytes a county with none damaged),
/// `castles_building` (C397, one byte a realm) and `siege_pack_events` (C455, one byte).
fn as_world_37(bytes: &[u8]) -> Vec<u8> {
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let (prefix_len, world_len) = (word(12), word(16));
    let start = save::HEADER_LEN + prefix_len;
    let world = &bytes[start..start + world_len];
    let k = l2_kingdom::save::HEADER_LEN;
    let dwellings = l2_kingdom::county::MAX_COUNTIES * 8 + 4;
    let ruins = l2_kingdom::county::MAX_COUNTIES * 4;
    let body = &world[k..world.len() - 8 - 1 - l2_kingdom::realm::MAX_REALMS - ruins - 36 - l2_kingdom::unit::MAX_UNITS - 9 - dwellings];
    let mut old = world[..k].to_vec();
    old[8..12].copy_from_slice(&37u32.to_le_bytes());
    old[20..24].copy_from_slice(&(body.len() as u32).to_le_bytes());
    old.extend_from_slice(body);
    old.extend_from_slice(&hash(body));
    let mut out = bytes[..start].to_vec();
    out[16..20].copy_from_slice(&(old.len() as u32).to_le_bytes());
    out.extend_from_slice(&old);
    let trailer = hash(&out[save::HEADER_LEN..]);
    out.extend_from_slice(&trailer);
    out
}

/// Ablation: `MIN_READABLE` at 38, the `version >= 38` read, or `offers_from_the_queue`.
#[test]
fn a_version_37_save_loads_with_its_queued_offers_and_no_others() {
    let mut game = Game::new(5);
    game.player = 1;
    let prompt = Record { to: 1, from: 3, group: 180, category: category::ALLIANCE_PROMPT, ..Record::default() };
    game.messages.enqueue(prompt, 1);
    game.kingdom.realms[2].pair_mut(4).alliance_offered = true;
    let bytes = save::encode(&game);

    let now = save::decode(&bytes, Tables::DEFAULT).expect("38 loads");
    assert!(now.kingdom.realms[2].pair(4).alliance_offered, "38 keeps its offers");
    let old = save::decode(&as_world_37(&bytes), Tables::DEFAULT).expect("37 loads");
    assert!(old.kingdom.realms[1].pair(3).alliance_offered, "the queued prompt's offer");
    assert!(!old.kingdom.realms[2].pair(4).alliance_offered, "no other");
    assert_eq!(old.messages.waiting(), now.messages.waiting());
    assert_eq!(old.kingdom.counties, now.kingdom.counties);
}

/// Ablation: the count `decode` makes for a save before 43, or its owner test.
#[test]
fn a_save_before_43_counts_the_castles_its_lords_are_building() {
    let mut game = Game::new(5);
    assert!(game.kingdom.set_county_count(5));
    for (id, owner, degraded) in [(1, 2, 1), (2, 2, 1), (3, 2, 0), (4, 3, 1), (5, 0, 1)] {
        let c = &mut game.kingdom.counties[id];
        (c.owner, c.castle_type, c.castle_degraded) = (owner, 1, degraded);
    }
    game.kingdom.realms[2].castles_building = 7;
    let bytes = save::encode(&game);
    let counts = |b: &[u8]| save::decode(b, Tables::DEFAULT).unwrap().kingdom.realms.map(|r| r.castles_building);
    assert_eq!(counts(&bytes), [0, 0, 7, 0, 0, 0], "43 keeps what it stored");
    assert_eq!(counts(&as_world_37(&bytes)), [0, 0, 2, 1, 0, 0]);
}


/// C455. Ablation: `before(44)` in `save::decode`.
#[test]
fn a_save_before_44_leaves_the_siege_pack_events_out_of_the_original_campaign_only() {
    use l2_game::victory::{GameType, Track};
    let dealt = |kind, track, old: bool| {
        let mut game = Game::new(5);
        (game.game_type, game.campaign.track) = (kind, track);
        let bytes = save::encode(&game);
        let bytes = if old { as_world_37(&bytes) } else { bytes };
        save::decode(&bytes, Tables::DEFAULT).unwrap().kingdom.options.siege_pack_events
    };
    assert!(!dealt(GameType::Campaign, Track::First, true));
    assert!(dealt(GameType::Campaign, Track::Second, true));
    assert!(dealt(GameType::Custom, Track::First, true));
    assert!(dealt(GameType::Campaign, Track::First, false), "44 keeps what it stored");
}

/// A stored save of the world version before this one loads; `docs/agents.md` *A save format
/// bump* asks for the last release's (#326). Ablation: `MIN_READABLE` at `VERSION`.
#[test]
fn a_stored_save_of_the_previous_world_version_loads() {
    let Ok(root) = std::env::var("LORDS2_FIXTURES") else { return };
    let Ok(dir) = std::fs::read_dir(std::path::Path::new(&root).join("ours")) else { return };
    let previous = l2_kingdom::save::VERSION - 1;
    let world_version = |b: &[u8]| {
        let prefix = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
        let at = save::HEADER_LEN + prefix + 8;
        b.get(at..at + 4).map(|v| u32::from_le_bytes(v.try_into().unwrap()))
    };
    let stored: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "l2sav")).collect();
    let older: Vec<_> = stored.iter().filter_map(|p| Some((p, std::fs::read(p).ok()?))).filter(|(_, b)| world_version(b) == Some(previous)).collect();
    assert!(!older.is_empty(), "no stored world-{previous} save in {root}/ours");
    for (path, bytes) in older {
        save::decode(&bytes, Tables::DEFAULT).unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
    }
}
