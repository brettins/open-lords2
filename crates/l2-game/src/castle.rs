//! `Battlefield_BuildCastle` (`0x0047C4BA`) opens the layout file itself, in
//! the middle of raising a battle, out of a process-global working directory:
//!
//! ```c
//! Restore_WorkingDir();
//! File_ReadChunk(s_Q_Q_Qbatfield_pl8 + index * 0x0E + 5, DAT_004EABEC, 1000, 0);
//! ```

use std::sync::OnceLock;

use l2_sim::CastleSheets;

static SHEETS: OnceLock<CastleSheets> = OnceLock::new();
static SKIRMISH_SHEETS: OnceLock<CastleSheets> = OnceLock::new();

pub fn publish(sheets: CastleSheets) -> bool {
    SHEETS.set(sheets).is_ok()
}

pub fn publish_from(read: impl Fn(&str) -> Option<Vec<u8>>) -> usize {
    if let Some(s) = read(CastleSheets::SKIRMISH_FILE).as_deref().and_then(CastleSheets::parse) {
        let _ = SKIRMISH_SHEETS.set(s);
    }
    let Some(bytes) = read(CastleSheets::FILE) else { return 0 };
    let Some(sheets) = CastleSheets::parse(&bytes) else { return 0 };
    let n = sheets.len();
    if publish(sheets) {
        n
    } else {
        SHEETS.get().map(CastleSheets::len).unwrap_or(0)
    }
}

pub fn sheet(level: u8) -> Option<&'static l2_sim::CastleSheet> {
    SHEETS.get()?.get(level)
}

/// `Battlefield_BuildCastle` (`0x0047C4BA`) of `DAT_0056D590` (`00420000.c:4624`): the list row is the castle.
pub fn skirmish_sheet(row: u8) -> Option<&'static l2_sim::CastleSheet> {
    SKIRMISH_SHEETS.get()?.get(row)
}

/// [D] ours: an install with no such row gets the stand-in castle and no tables.
pub fn skirmish_field(row: u8) -> (l2_sim::Battlefield, Option<l2_sim::CastleTables>) {
    match skirmish_sheet(row) {
        Some(sheet) => (l2_sim::castle::build_skirmish(row, sheet), Some(l2_sim::castle::tables(sheet))),
        None => (l2_sim::siege::our_castle(row), None),
    }
}

pub fn loaded() -> bool {
    SHEETS.get().is_some()
}
