mod methods;
mod screen_impl;

use super::*;
use crate::press::Press;
use crate::saves::{self, Entry};

pub struct SaveLoadScreen {
    mode: Mode,
    pub(super) entries: Vec<Entry>,
    /// C416: the original's saves are in `entries`; they need `Assets`, which `new` has not.
    gathered: bool,
    /// `g_fileListTop` (`0x004EA1A0`) — the index the visible page starts at.
    pub(super) top: usize,
    selected: Option<usize>,
    /// **The edit buffer the name field shows — `DAT_004EA130`.**
    name: crate::text::TextField,
    status: Status,
    press: Press,
    /// `DAT_0057D3C4` — frames left before the load or the save; 0 is none.
    working: u8,
    /// `DAT_00591548`, the failure latch: set, the count ends by clearing it instead of working.
    pub(super) latched: bool,
    /// `g_redrawRequest = 2` — `SaveLoad_Tick` (`0x004AD9F0`) sets it after the
    /// three `g_screenId` arms, so the frame the count reaches zero is painted
    /// whatever the outcome was.
    redraw: bool,
    /// Box origin less `Screen_SaveLoad`'s `(0x10, 0x90)`: `SaveLoad_DrawStatus` 0x004149EC
    /// takes `(0x60, 10)` on the front end's page 3, `Widget_Draw(0x60,10,..)` 004b0000.c:7067. [V]
    pub(super) shift: (i32, i32),
    /// C263: the lobby's *Continue a saved game*; a load goes to the room.
    pub(super) resume: bool,
    /// C410: opened on the first event, tick or draw with `Prefs::save_list` on.
    list: Option<super::list::SaveList>,
    /// C410: the file of the row the list picked; a hand-named file need not match its name in the box.
    picked: Option<std::path::PathBuf>,
}

/// [D] C411: `INSETS`' name box less its edges.
pub(super) const NAME_ROOM: i32 = INSETS[1].2 - 10;

/// `Edit_Begin(&DAT_004EA130, 8, 0xA0, 1)` — the save box's own arguments, and
/// **one of the three is deliberately not the original's.**
///
/// * **eight characters — not reproduced.** Eight is a DOS 8.3 file name, and
///   the game appends the extension itself (`SaveLoad_Tick` copies twelve bytes
///   of the buffer and calls `FUN_004AF675` to add `.sav`, `.svb` or `.sva`).
pub(super) fn begin_name(seed: &str) -> crate::text::TextField {
    crate::text::TextField::begin(seed, saves::MAX_NAME, 0xA0, crate::text::Kind::Filename)
}

