//! #100: the custom-game page's Import. [D] ours: `Lords2.exe` has no import; a player
//! copied a pack over the install (`map_pack`).

use std::path::{Path, PathBuf};

use l2_formats::L2Map;

use super::custom_maps::{self, id_of};
use super::map_pack::{self, PackError};
use super::Assets;

/// not-encoded: the page asks, the app answers outside the tick (`app_frame.rs`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mailbox {
    pub picked: Option<Vec<PathBuf>>,
    /// Validated Lord Editor download, held in memory until the app owns the assets.
    pub(crate) downloaded: Option<(String, Vec<u8>)>,
    pub report: Option<Report>,
}

impl Mailbox {
    pub fn pending(&self) -> bool {
        self.picked.is_some() || self.downloaded.is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Duplicate,
    Repeated,
    Full,
    Archive,
    NotAMap,
    PackIncomplete,
    PackUnchanged,
    Unreadable,
    Unsaved,
}

impl Reason {
    pub fn text(self) -> &'static str {
        match self {
            Reason::Duplicate => "Already in your maps.",
            Reason::Repeated => "The same map as another file you picked.",
            Reason::Full => "You have as many custom maps as the game can hold.",
            Reason::Archive => "An archive, which cannot be read.",
            Reason::NotAMap => "Not a map file.",
            Reason::PackIncomplete => "The pack's other files are missing.",
            Reason::PackUnchanged => "No maps in it differ from the game's own.",
            Reason::Unreadable => "The file could not be read.",
            Reason::Unsaved => "Your maps folder could not be written to.",
        }
    }

    pub fn advice(self) -> Option<&'static str> {
        match self {
            Reason::Archive => Some("Open an archive first, then import the maps inside it."),
            Reason::Full => Some("Delete maps you no longer play from the maps folder beside your saves, then import again."),
            Reason::PackIncomplete => {
                Some("Import L2_maps.dat from the folder the pack was unpacked into, beside its L2.eng and map07.pl8 to map10.pl8.")
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// `(name in the list, file picked)`, in list order.
    pub imported: Vec<(String, String)>,
    pub refused: Vec<(String, Reason)>,
    /// The new map that sorts first, to select.
    pub first_slot: Option<usize>,
    /// Neither kdialog nor zenity answered (`os::pick_files`).
    pub no_picker: bool,
}

impl Report {
    pub fn advice(&self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for a in self.refused.iter().filter_map(|(_, r)| r.advice()) {
            if !out.contains(&a) {
                out.push(a);
            }
        }
        out
    }
}

struct Candidate {
    picked: String,
    stem: String,
    bytes: Vec<u8>,
}

pub fn import(assets: &mut Assets, picked: &[PathBuf], dir: &Path) -> Report {
    let mut report = Report::default();
    let mut found: Vec<Candidate> = Vec::new();
    for path in picked {
        let file = path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |f| f.to_string_lossy().into_owned());
        let ext = path.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if matches!(ext.as_str(), "rar" | "zip" | "7z") {
            report.refused.push((file, Reason::Archive));
        } else if map_pack::is_pack(&file) {
            match map_pack::read(path, |s| assets.installed_slot(s).map(<[u8]>::to_vec)) {
                Ok(maps) => found.extend(maps.into_iter().map(|(name, bytes)| Candidate { picked: file.clone(), stem: name, bytes })),
                Err(PackError::Incomplete) => report.refused.push((file, Reason::PackIncomplete)),
                Err(PackError::Unchanged) => report.refused.push((file, Reason::PackUnchanged)),
                Err(PackError::Broken) => report.refused.push((file, Reason::NotAMap)),
            }
        } else {
            match std::fs::read(path) {
                Ok(bytes) if L2Map::parse(&bytes).is_ok_and(|m| !m.slot().is_empty()) => {
                    let stem = path.file_stem().map_or_else(|| "map".into(), |s| s.to_string_lossy().into_owned());
                    found.push(Candidate { picked: file, stem, bytes });
                }
                Ok(_) => report.refused.push((file, Reason::NotAMap)),
                Err(_) => report.refused.push((file, Reason::Unreadable)),
            }
        }
    }
    install(assets, dir, found, report)
}

fn install(assets: &mut Assets, dir: &Path, found: Vec<Candidate>, mut report: Report) -> Report {
    let known: Vec<u64> = assets.custom_maps().iter().map(|c| c.id).collect();
    let room = custom_maps::MAX_CUSTOM.saturating_sub(known.len());
    let mut batch: Vec<u64> = Vec::new();
    let mut existing: Option<usize> = None;
    let mut added: Vec<(String, Vec<u8>)> = Vec::new();
    let mut picked_of: Vec<(u64, String)> = Vec::new();
    for c in found {
        let id = id_of(&c.bytes);
        let label = if map_pack::is_pack(&c.picked) { format!("{} ({})", c.stem, c.picked) } else { c.picked.clone() };
        if known.contains(&id) {
            existing = existing.or_else(|| assets.custom_maps().iter().find(|m| m.id == id).map(|m| m.slot));
            report.refused.push((label, Reason::Duplicate));
            continue;
        }
        if batch.contains(&id) {
            report.refused.push((label, Reason::Repeated));
            continue;
        }
        if batch.len() >= room {
            report.refused.push((label, Reason::Full));
            continue;
        }
        let Some(stored) = custom_maps::store(dir, &c.stem, &c.bytes) else {
            report.refused.push((label, Reason::Unsaved));
            continue;
        };
        batch.push(id);
        picked_of.push((id, c.picked));
        let name = stored.file_name().map_or_else(String::new, |f| f.to_string_lossy().into_owned());
        added.push((name, c.bytes));
    }
    let before = assets.custom_maps().len();
    for why in assets.add_custom_maps(added) {
        let file = why.split_once(':').map_or(why.as_str(), |(f, _)| f).to_string();
        let _ = std::fs::remove_file(dir.join(&file));
        report.refused.push((file, Reason::NotAMap));
    }
    for c in &assets.custom_maps()[before..] {
        let picked = picked_of.iter().find(|(id, _)| *id == c.id).map_or_else(String::new, |(_, p)| p.clone());
        report.imported.push((c.name.clone(), picked));
        report.first_slot = Some(report.first_slot.map_or(c.slot, |s: usize| s.min(c.slot)));
    }
    report.first_slot = report.first_slot.or(existing);
    report
}

pub fn service(mailbox: &mut Mailbox, assets: &mut Assets) {
    if let Some((slug, bytes)) = mailbox.downloaded.take() {
        mailbox.report = Some(install_download(assets, custom_maps::user_dir().as_deref(), slug, bytes));
        return;
    }
    let Some(picked) = mailbox.picked.take() else { return };
    let Some(dir) = custom_maps::user_dir() else {
        let refused = picked.iter().map(|p| (p.to_string_lossy().into_owned(), Reason::Unsaved)).collect();
        mailbox.report = Some(Report { refused, ..Report::default() });
        return;
    };
    mailbox.report = Some(import(assets, &picked, &dir));
}

pub(crate) fn install_download(assets: &mut Assets, dir: Option<&Path>, slug: String, bytes: Vec<u8>) -> Report {
    let picked = "Lord Editor".to_string();
    let Some(dir) = dir else {
        return Report { refused: vec![(picked, Reason::Unsaved)], ..Report::default() };
    };
    // Prefix keeps device names like "con" out of the Windows file namespace.
    let file = Candidate { picked, stem: format!("lord-editor-{slug}"), bytes };
    install(assets, dir, vec![file], Report::default())
}

#[cfg(test)]
#[path = "map_import_tests.rs"]
mod tests;
