//! [D] ours, #192: `l2_game::pointer_grab` on the real window.

use std::sync::{Arc, OnceLock};

use l2_game::pointer_grab::Surface;
use winit::window::{CursorGrabMode, Window};

/// For the panic hook, which has no `App`.
static WINDOW: OnceLock<Arc<Window>> = OnceLock::new();

/// `Confined`, never `Locked`: winit 0.30.13 `CursorGrabMode`. X11 `XGrabPointer(confine_to)`,
/// Windows `ClipCursor`, Wayland `zwp_pointer_constraints_v1` (`NotSupported` without it; applied
/// when the pointer is next over the surface), macOS `NotSupported`.
struct Win<'a>(&'a Window);

impl Surface for Win<'_> {
    fn confine(&mut self, on: bool) -> Result<(), String> {
        let mode = if on { CursorGrabMode::Confined } else { CursorGrabMode::None };
        self.0.set_cursor_grab(mode).map_err(|e| e.to_string())
    }
}

pub(crate) fn remember(window: &Arc<Window>) {
    let _ = WINDOW.set(Arc::clone(window));
}

/// The crash dialog needs the pointer; an X11 grab outlives a hung window.
pub(crate) fn free_for_crash() {
    if let Some(w) = WINDOW.get() {
        let _ = w.set_cursor_grab(CursorGrabMode::None);
    }
}

impl super::App {
    pub(crate) fn sync_grab(&mut self) {
        let Some(w) = &self.window else { return };
        let p = &self.game.prefs;
        if let Some(line) = self.grab.sync(p.keep_pointer, p.full_screen, &mut Win(w)) {
            eprintln!("{line}");
        }
    }

    pub(crate) fn free_pointer(&mut self) {
        if let Some(w) = &self.window {
            self.grab.drop_hold(&mut Win(w));
        }
    }
}
