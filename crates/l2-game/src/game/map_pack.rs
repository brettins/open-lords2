//! #100: a map pack's `L2_maps.dat` as `.l2map` files — `docs/formats/l2map.md`.
//! [D] ours: a pack is installed by overwriting slots 24–39 of `L2_maps.dat`, `L2.eng` groups
//! 100/101 and `map07…map10.pl8`, which `Map_LoadPlanes` (`0x00467770`) and `Minimap_Load`
//! (`0x0046A037`) then read as the game's own.

use std::path::{Path, PathBuf};

use l2_formats::l2map::{self, QUARTER_LEN};
use l2_formats::maps::SLOT_LEN;
use l2_formats::L2Map;

use super::custom_maps::{COUNTY_STRIDE, GROUP_COUNTY, GROUP_MAP};
use crate::shell::Eng;

/// [V] `l2map.md`: the pack's maps and nothing else differ from the shipped file.
pub const PACK_SLOTS: std::ops::Range<usize> = 24..40;
/// `Minimap_Load` (`0x0046A037`, `00460000.c:6407-6410`): frame `(s & 3) * 5` and the one after it,
/// each `0x4000` bytes at the `u32` offset `0xC + frame * 0x10` names.
const FRAME_LEN: usize = 0x4000;
/// Map, county 0 and counties 1..16: the strings an `.l2map` carries.
const STRINGS: usize = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackError {
    /// `L2.eng` or a `mapNN.pl8` is not beside the `.dat`, or is too short.
    Incomplete,
    /// Every pack slot is the installed game's own.
    Unchanged,
    /// Slots differ but none is a map.
    Broken,
}

pub fn is_pack(file: &str) -> bool {
    file.eq_ignore_ascii_case("L2_maps.dat")
}

/// `mapNN.pl8` holds slots `4(NN-1)` … `4(NN-1)+3` (`Minimap_Load`, `s >> 2`).
pub fn minimap_file(slot: usize) -> String {
    format!("map{:02}.pl8", slot / 4 + 1)
}

/// `(map name, .l2map bytes)` per slot that differs from `installed(slot)`.
pub fn read(dat: &Path, installed: impl Fn(usize) -> Option<Vec<u8>>) -> Result<Vec<(String, Vec<u8>)>, PackError> {
    let dir = dat.parent().unwrap_or(Path::new("."));
    let bytes = std::fs::read(dat).map_err(|_| PackError::Incomplete)?;
    let eng = beside(dir, "L2.eng").and_then(|p| std::fs::read(p).ok()).and_then(|b| Eng::parse(b).ok());
    let eng = eng.ok_or(PackError::Incomplete)?;
    let mut maps = Vec::new();
    let mut differed = false;
    for s in PACK_SLOTS {
        let Some(slot) = bytes.get(s * SLOT_LEN..(s + 1) * SLOT_LEN) else { break };
        if slot.iter().all(|&b| b == 0) || installed(s).as_deref() == Some(slot) {
            continue;
        }
        differed = true;
        let pl8 = beside(dir, &minimap_file(s)).and_then(|p| std::fs::read(p).ok()).ok_or(PackError::Incomplete)?;
        let quarter = quarter(&pl8, s).ok_or(PackError::Incomplete)?;
        let strings: Vec<String> = std::iter::once(eng.text(GROUP_MAP, s).to_string())
            .chain((0..STRINGS - 1).map(|c| eng.text(GROUP_COUNTY, s * COUNTY_STRIDE + c).to_string()))
            .collect();
        let file = l2map::build(slot, &quarter, &strings);
        if L2Map::parse(&file).is_ok_and(|m| !m.slot().is_empty()) {
            maps.push((strings[0].clone(), file));
        }
    }
    if maps.is_empty() {
        return Err(if differed { PackError::Broken } else { PackError::Unchanged });
    }
    Ok(maps)
}

/// [D] the `.l2map` keeps all five frames; frames 2-4 follow frame 1 in every file `l2map.md` measured.
fn quarter(pl8: &[u8], slot: usize) -> Option<Vec<u8>> {
    let at = |frame: usize| -> Option<usize> {
        let b = pl8.get(0xC + frame * 0x10..0x10 + frame * 0x10)?;
        Some(u32::from_le_bytes(b.try_into().ok()?) as usize)
    };
    let (counties, shades) = (at((slot & 3) * 5)?, at((slot & 3) * 5 + 1)?);
    let mut q = pl8.get(counties..counties + FRAME_LEN)?.to_vec();
    q.extend_from_slice(pl8.get(shades..shades + FRAME_LEN)?);
    let rest = pl8.get(shades + FRAME_LEN..).unwrap_or_default();
    q.extend(rest.iter().copied().chain(std::iter::repeat(0)).take(QUARTER_LEN - 2 * FRAME_LEN));
    Some(q)
}

/// The packs are DOS-era archives: `MAP07.PL8` and `map07.pl8` are one file.
fn beside(dir: &Path, name: &str) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| p.file_name().is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(name)))
}

#[cfg(test)]
#[path = "map_pack_tests.rs"]
mod tests;
