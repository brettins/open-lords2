//! Custom maps: `.l2map` files as slots 60.. — #47, `docs/formats/l2map.md`.
//! [D] ours: `Lords2.exe` reads no such file; its slots come only from `L2_maps.dat` through
//! `Map_LoadPlanes` (`0x00467770`), `Map_LoadLattice` (`0x0046797D`) and `Minimap_Load`
//! (`0x0046A037`), which these feed.

use std::path::{Path, PathBuf};

use l2_formats::maps::SLOT_LEN;
use l2_formats::L2Map;
use l2_view::chrome::Minimap;

/// `FUN_0046A101` lists slots `local_8 < 0x3c` (`00460000.c:6428`); group 101 names those 60.
pub const FIRST_CUSTOM_SLOT: usize = 60;
/// `net::Setup::map` is a `u8`.
pub const MAX_CUSTOM: usize = 256 - FIRST_CUSTOM_SLOT;
pub use crate::shell::{
    COUNTY_NAME_GROUP as GROUP_COUNTY, COUNTY_NAME_STRIDE as COUNTY_STRIDE, MAP_NAME_GROUP as GROUP_MAP,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapRef {
    pub id: u64,
    pub name: String,
}

/// A save names its custom map by hash; the slot is wherever this machine put it.
pub fn bind(game: &mut crate::Game, maps: &[CustomMap]) -> Result<(), crate::save::LoadError> {
    let Some(want) = &game.custom_map else { return Ok(()) };
    let found = by_id(maps, want.id);
    game.map_slot = found.ok_or_else(|| crate::save::LoadError::MissingMap(want.name.clone()))?.slot;
    Ok(())
}

pub fn by_id(maps: &[CustomMap], id: u64) -> Option<&CustomMap> {
    maps.iter().find(|m| m.id == id)
}

pub fn id_of(file: &[u8]) -> u64 {
    l2_net::hash::xxhash64(file, 0)
}

pub struct CustomMap {
    pub file: String,
    pub id: u64,
    pub name: String,
    pub slot: usize,
    counties: Vec<u8>,
    shades: Vec<u8>,
    /// #48: the whole file, which a host sends in `Start::setup`.
    pub bytes: std::sync::Arc<[u8]>,
}

impl CustomMap {
    pub fn map_ref(&self) -> MapRef {
        MapRef { id: self.id, name: self.name.clone() }
    }

    pub fn minimap(&self) -> Minimap {
        Minimap { counties: self.counties.clone(), shades: self.shades.clone() }
    }
}

/// [D] ours: beside `saves/`, as `replays/` is (`net/replay.rs`).
pub fn user_dir() -> Option<PathBuf> {
    Some(crate::saves::dir()?.parent()?.join("maps"))
}

/// [D] ours, #48: a map a host sent stays in the player's folder, so a restarted seat can
/// rejoin and a later game can pick it. Nothing is written when a file with its bytes is there.
pub fn keep(file: &[u8]) -> Option<PathBuf> {
    let dir = user_dir()?;
    if read_dir(&dir).iter().any(|(_, b)| id_of(b) == id_of(file)) {
        return None;
    }
    store(&dir, &L2Map::parse(file).ok()?.name, file)
}

/// `<stem>.l2map` in `dir`, or `<stem> <hash>.l2map` when another file has the name.
pub fn store(dir: &Path, stem: &str, file: &[u8]) -> Option<PathBuf> {
    let safe: String = stem.chars().filter(|c| c.is_ascii_alphanumeric() || " -_.()".contains(*c)).collect();
    let stem = if safe.trim().is_empty() { "map".to_string() } else { safe.trim().to_string() };
    let mut path = dir.join(format!("{stem}.l2map"));
    if path.exists() {
        path = dir.join(format!("{stem} {:08x}.l2map", id_of(file) as u32));
    }
    std::fs::create_dir_all(dir).ok()?;
    // A previous import can already own the suffixed path as well.
    use std::io::Write;
    let mut output = std::fs::File::create_new(&path).ok()?;
    if output.write_all(file).is_err() {
        drop(output);
        let _ = std::fs::remove_file(&path);
        return None;
    }
    Some(path)
}

pub fn read_dir(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    rd.filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("l2map")))
        .filter_map(|p| Some((p.file_name()?.to_string_lossy().into_owned(), std::fs::read(&p).ok()?)))
        .collect()
}

pub struct Parsed {
    pub maps: Vec<(CustomMap, L2Map)>,
    pub refused: Vec<String>,
}

/// [D] ours: one map per xxhash64; slots by name then file, never the folder's order.
pub fn parse_all(files: Vec<(String, Vec<u8>)>, first_slot: usize, known: &[u64]) -> Parsed {
    let mut refused = Vec::new();
    let mut maps: Vec<(CustomMap, L2Map)> = Vec::new();
    for (file, bytes) in files {
        let id = id_of(&bytes);
        if known.contains(&id) || maps.iter().any(|(m, _)| m.id == id) {
            continue;
        }
        match L2Map::parse(&bytes) {
            Ok(m) if m.slot().is_empty() => refused.push(format!("{file}: the map is empty")),
            Ok(m) => maps.push((
                CustomMap {
                    file,
                    id,
                    name: m.name.clone(),
                    slot: 0,
                    counties: m.minimap_counties.clone(),
                    shades: m.minimap_shades.clone(),
                    bytes: bytes.as_slice().into(),
                },
                m,
            )),
            Err(e) => refused.push(format!("{file}: {e}")),
        }
    }
    maps.sort_by(|(a, _), (b, _)| {
        (a.name.to_lowercase(), &a.file).cmp(&(b.name.to_lowercase(), &b.file))
    });
    let shown: Vec<String> = (0..maps.len())
        .map(|i| {
            let (c, _) = &maps[i];
            let twin = (0..maps.len()).any(|j| j != i && maps[j].0.name.eq_ignore_ascii_case(&c.name));
            let stem = c.file.rsplit_once('.').map_or(c.file.as_str(), |(s, _)| s);
            if twin { format!("{} ({stem})", c.name) } else { c.name.clone() }
        })
        .collect();
    for ((c, m), name) in maps.iter_mut().zip(shown) {
        m.name = name.clone();
        c.name = name;
    }
    let room = MAX_CUSTOM.saturating_sub(first_slot - FIRST_CUSTOM_SLOT);
    for (file, _) in maps.iter().skip(room).map(|(c, l)| (c.file.clone(), l)) {
        refused.push(format!("{file}: more than {MAX_CUSTOM} custom maps"));
    }
    maps.truncate(room);
    for (i, (c, _)) in maps.iter_mut().enumerate() {
        c.slot = first_slot + i;
    }
    Parsed { maps, refused }
}

/// [V] `maps.md` §1.2: the Windows file's 60..79 are blank and unnamed; the DOS file has 40.
pub fn resize_slots(maps: &mut Vec<u8>, slots: usize) {
    maps.resize(slots * SLOT_LEN, 0);
}

/// Strings for `L2.eng` groups 101 and 100 at this slot, all twenty county indices.
pub fn names(slot: usize, m: &L2Map) -> Vec<(usize, usize, String)> {
    let mut out = vec![(GROUP_MAP, slot, m.name.clone())];
    for c in 0..COUNTY_STRIDE {
        let text = match c {
            0 => m.outside.clone(),
            n => m.counties.get(n - 1).cloned().unwrap_or_default(),
        };
        out.push((GROUP_COUNTY, slot * COUNTY_STRIDE + c, text));
    }
    out
}

#[cfg(test)]
#[path = "custom_maps_tests.rs"]
mod tests;
