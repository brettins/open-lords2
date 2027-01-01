//! C416: what a campaign `.sav` holds outside its counties, realms, units and map, and the load list's reader.
use l2_formats::save::{Layout, Save};
use l2_game::original_saves::Originals;
use l2_game::saves::Error;
use l2_game::victory::{GameType, Track};
use l2_game::{scenario, Game};
use l2_kingdom::tables::Tables;
use l2_kingdom::Quirks;
use l2_mods::vfs::Vfs;
use std::path::PathBuf;

/// A folder standing in for the install: `Lords2.exe` and whatever a test puts beside it.
struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str, exe: Option<&[u8]>) -> Folder {
        let dir = std::env::temp_dir().join(format!("l2-c416-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let folder = Folder(dir);
        if let Some(exe) = exe {
            folder.put("Lords2.exe", exe);
        }
        folder
    }

    fn put(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).expect("written");
        path
    }

    fn originals(&self) -> Originals {
        let mut vfs = Vfs::new();
        vfs.push_layer("base", &self.0).expect("mounts");
        Originals::of(&vfs).expect("a base layer")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fixture_bytes(name: &str) -> Option<Vec<u8>> {
    std::fs::read(l2_testkit::find(&l2_testkit::fixtures_dir()?, name)?).ok()
}

macro_rules! need {
    ($e:expr) => {
        match $e {
            Some(v) => v,
            None => l2_testkit::skip!("no fixture or no Lords2.exe"),
        }
    };
}

fn load(name: &str) -> Option<(Save, Game)> {
    let save = l2_testkit::fixture_save(name).ok()?;
    let game = scenario::from_save(&save, Tables::DEFAULT).expect("loads");
    Some((save, game))
}

/// `siege-aftersie.sav` is map 0 of the first campaign, slot 17, on turn 14.
/// Ablations: the `which_game` and `history` lines of `saved_campaign::resume`; C455, `siege_pack_events` in `which_game`.
#[test]
fn a_campaign_save_knows_its_campaign_and_its_graphs() {
    let (save, game) = need!(load("siege-aftersie.sav"));
    assert_eq!((game.game_type, game.campaign.track, game.campaign.map), (GameType::Campaign, Track::First, 0));
    assert!(!game.kingdom.options.siege_pack_events);
    assert_eq!(game.campaign.current().expect("a map").scenario, game.map_slot);
    let history = &game.kingdom.history;
    assert_eq!(history.len(), save.i32_at(0x0055_3F30).unwrap() as usize);
    assert_eq!(history.len(), game.kingdom.turn_count as usize);
    let latest = history.latest().expect("a turn");
    for c in 1..=game.kingdom.county_count {
        assert!(latest[c - 1].population > 0, "county {c}");
        assert!((0..=100).contains(&latest[c - 1].happiness), "county {c}");
    }
    assert_eq!(i32::from(game.kingdom.campaign.battle_county), save.i32_at(0x0056_822C).unwrap());
    assert_ne!(game.kingdom.campaign.battle_county, 0);
    assert_eq!(game.campaign.ranking.leader, 1);
    assert_eq!(game.campaign.ranking.opponents_remaining, 1);
}

/// No save on hand holds a letter, so one is put in Realm 2's first slot. Ablation: `letters`.
#[test]
fn a_letter_waiting_for_a_lord_is_still_waiting() {
    let exe = need!(l2_testkit::executable());
    let mut bytes = need!(fixture_bytes("siege-aftersie.sav"));
    let layout = Layout::from_executable(&exe).expect("a table");
    let at = layout.offset_of(0x0053_F0F0 + 2 * 5 * 8).expect("saved");
    bytes[at..at + 8].copy_from_slice(&[1, 0, 3, 0, 0xF4, 1, 0, 0]);
    let save = Save::with_layout(layout, bytes).expect("a save");
    let game = scenario::from_save(&save, Tables::DEFAULT).expect("loads");
    let slot = game.kingdom.diplomacy.inbox[2][0];
    assert_eq!((slot.from, slot.kind, slot.county, slot.gold), (1, 0, 3, 500));
}

/// Ablation: the `field_playlist` line of `saved_campaign::resume`.
#[test]
fn the_next_battle_takes_the_field_the_save_had_next() {
    let (save, game) = need!(load("battle-after.sav"));
    let playlist = &game.kingdom.campaign.field_playlist;
    let cursor = save.i32_at(0x0056_53F8).unwrap() as u32;
    assert_eq!(playlist.cursor() as u32, cursor);
    assert_eq!(playlist.budget(), save.u8_at(0x0055_3080 + cursor).unwrap());
    assert_eq!(game.kingdom.campaign.battle_selectors.0 as i32, save.i32_at(0x0056_D6B0).unwrap());
}

/// Every save on hand, through the reader the load list uses, and back out of a save of ours.
/// Ablation: the `fixes` lines of `Originals::read`.
#[test]
fn every_original_save_loads_and_can_be_saved_as_ours() {
    let exe = need!(l2_testkit::executable());
    let fixtures = need!(l2_testkit::fixtures_dir());
    let folder = Folder::new("every", Some(&exe));
    for file in std::fs::read_dir(fixtures).expect("fixtures").flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        if name.ends_with(".sav") {
            folder.put(&name.replace(".sav", ".SAV"), &std::fs::read(file.path()).expect("read"));
        }
    }
    let originals = folder.originals();
    let list = originals.list();
    assert!(list.len() >= 20, "{} saves", list.len());
    let fixes = Quirks::from_bits(1);
    for entry in &list {
        assert!(entry.original && entry.name.ends_with(".sav"), "{}", entry.name);
        let game = originals.read(&entry.path, Tables::DEFAULT, fixes).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(game.kingdom.options.quirks, fixes);
        let ours = l2_game::save::encode(&game);
        let back = l2_game::save::decode(&ours, Tables::DEFAULT).expect("our own save");
        assert_eq!(l2_game::save::encode(&back), ours, "{}", entry.name);
    }
}

/// Ablations: `Error::NoLayout` in `Originals::read`; the guard in `saves::remove_path`.
#[test]
fn a_save_that_cannot_be_read_is_refused_and_none_is_ever_removed() {
    let exe = need!(l2_testkit::executable());
    let bytes = need!(fixture_bytes("battle-before.sav"));
    let read = |o: &Originals, p: &PathBuf| o.read(p, Tables::DEFAULT, Quirks::FAITHFUL);

    let bare = Folder::new("bare", None);
    let path = bare.put("a.sav", &bytes);
    assert!(matches!(read(&bare.originals(), &path), Err(Error::NoLayout)));

    let folder = Folder::new("bad", Some(&exe));
    let originals = folder.originals();
    let short = folder.put("short.sav", &bytes[..bytes.len() - 1]);
    let zeros = folder.put("zeros.sav", &vec![0; bytes.len()]);
    let ones = folder.put("ones.sav", &vec![0xFF; bytes.len()]);
    for path in [&short, &zeros, &ones] {
        assert!(matches!(read(&originals, path), Err(Error::Original { .. })), "{}", path.display());
        assert!(l2_game::saves::remove_path(path).is_err());
        assert!(path.exists());
    }
}

/// Ablations: the `in_range` lines of `saved_campaign::resume`. `g_realms` `0x0057BF00`, ally `+0x81`.
#[test]
fn a_value_no_table_holds_is_refused() {
    let exe = need!(l2_testkit::executable());
    let good = need!(fixture_bytes("battle-before.sav"));
    let layout = Layout::from_executable(&exe).expect("a table");
    let realm = l2_formats::save::REALM_STRIDE as u32;
    for (what, va) in [("ally", 0x0057_BF00 + realm + 0x81), ("battlefield", 0x0056_53F8), ("battle county", 0x0056_822C)] {
        let mut bytes = good.clone();
        bytes[layout.offset_of(va).expect("saved")] = 0xFF;
        let save = Save::with_layout(layout.clone(), bytes).expect("a save");
        let got = scenario::from_save(&save, Tables::DEFAULT).err();
        assert!(matches!(got, Some(scenario::Error::Value { what: w, .. }) if w == what), "{what}: {got:?}");
    }
}
