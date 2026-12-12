//! C301, #187: the tips read, in a file of their own. A build from before the record rewrites
//! `prefs.ini` without the keys it does not know, and never writes this.

use std::path::Path;

pub const FILE: &str = "tips.read";

/// `[D]` ours, #187: the record at start-up, where `FUN_00476A5D` (`0x00476A5D`) clears `g_tipShown`. A `prefs.ini` with no record beside it is an install
/// played before the record existed: every tip read. No `prefs.ini` is a new install.
pub fn load(dir: &Path, had_prefs: bool) -> u32 {
    let kept = std::fs::read_to_string(dir.join(FILE)).ok().and_then(|t| t.trim().parse::<u32>().ok());
    match kept {
        Some(read) => read & super::READ_MASK,
        None if had_prefs => super::READ_MASK,
        None => 0,
    }
}

/// `[D]` ours, C301: `g_tipShown` is outside what `Options_Save` (`0x004AE15F`) writes.
pub fn save(dir: &Path, read: u32) -> Result<(), crate::saves::Error> {
    crate::saves::replace(&dir.join(FILE), read.to_string().as_bytes())
}
