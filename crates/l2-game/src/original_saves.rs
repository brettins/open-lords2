//! C416, `[D]` ours: the original's own saves in our load list, read in place and never written.
//!
//! `Menu_LoadGame` (`0x00433E93`) lists `*.sav` in the game's folder (`Files_Enumerate(0x4d5720, 0)`), and
//! `*.sva` or `*.svb` in a network game, which are not listed here. `[V]`

use std::path::{Path, PathBuf};

use l2_formats::save::{Layout, Save};
use l2_kingdom::tables::Tables;
use l2_kingdom::Quirks;
use l2_mods::vfs::Vfs;

use crate::game::Game;
use crate::saves::{Entry, Error};
use crate::scenario::{self, EXECUTABLE};

pub const EXTENSION: &str = "sav";

/// The folder the player pointed us at, and the block table of the `Lords2.exe` in it.
#[derive(Debug, Clone)]
pub struct Originals {
    dir: PathBuf,
    /// `None`: no `Lords2.exe`, or one whose `g_saveBlocks` is not at `0x004DE960`.
    layout: Option<Layout>,
}

pub fn is_original(path: &Path) -> bool {
    path.extension().is_some_and(|x| x.eq_ignore_ascii_case(EXTENSION))
}

impl Originals {
    pub fn of(vfs: &Vfs) -> Option<Originals> {
        let dir = vfs.layers().first()?.root.clone();
        let layout = vfs.read(EXECUTABLE).ok().and_then(|exe| Layout::from_executable(&exe).ok());
        Some(Originals { dir, layout })
    }

    /// Named with the extension, so that `lastturn.sav` and our `lastturn` are two names.
    pub fn list(&self) -> Vec<Entry> {
        let Ok(files) = std::fs::read_dir(&self.dir) else { return Vec::new() };
        let entry = |f: std::fs::DirEntry| {
            let path = f.path();
            let meta = f.metadata().ok().filter(|m| m.is_file() && is_original(&path))?;
            let name = path.file_name()?.to_str()?.to_ascii_lowercase();
            Some(Entry { name, path, bytes: meta.len(), original: true })
        };
        let mut out: Vec<Entry> = files.flatten().filter_map(entry).collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    pub fn read(&self, path: &Path, tables: Tables, fixes: Quirks) -> Result<Game, Error> {
        let bytes = std::fs::read(path).map_err(|e| crate::saves::io(path, e))?;
        let layout = self.layout.clone().ok_or(Error::NoLayout)?;
        let refused = |detail: scenario::Error| Error::Original { path: path.to_path_buf(), detail };
        let save = Save::with_layout(layout, bytes).map_err(|e| refused(e.into()))?;
        let mut game = scenario::from_save(&save, tables).map_err(refused)?;
        crate::save::resume(&mut game);
        crate::saves::alone(&mut game);
        // The original has no such switches, so these are the ones a new game would take (C315).
        game.kingdom.options.quirks = fixes;
        if let Some(b) = game.battle.as_mut() {
            b.runner.ai.quirks = fixes;
        }
        // No checksum guards a `.sav`. What our own save could not hold is refused now, not when the player saves.
        let ours = crate::save::encode(&game);
        crate::save::decode(&ours, tables).map_err(|detail| Error::Load { name: path.display().to_string(), detail })?;
        Ok(game)
    }
}
