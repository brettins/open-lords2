
mod fixtures;
pub use fixtures::*;

use std::path::{Path, PathBuf};

pub use l2_formats::save::{Save, SaveError};

pub mod pe;
pub mod worlds;

pub const INSTALL_VAR: &str = "LORDS2_DIR";

pub const FIXTURES_VAR: &str = "LORDS2_FIXTURES";

pub const LOCAL_PATHS: &str = "paths.local";

pub const DOS_INSTALL_VAR: &str = "LORDS2_DOS_DIR";

pub fn install_dir() -> Option<PathBuf> {
    dir(INSTALL_VAR)
}

/// A file of the install by name, whatever its case on disk: the GOG install has
/// `Batfield.pl8` where `s_batfield_pl8` says `batfield.pl8`, and Linux tells them apart (#231).
pub fn install_file(name: &str) -> Option<PathBuf> {
    let dir = install_dir()?;
    let exact = dir.join(name);
    if exact.is_file() {
        return Some(exact);
    }
    std::fs::read_dir(&dir).ok()?.filter_map(|e| e.ok()).map(|e| e.path()).find(|p| {
        p.is_file() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case(name))
    })
}

pub fn fixtures_dir() -> Option<PathBuf> {
    dir(FIXTURES_VAR)
}

pub fn dos_install_dir() -> Option<PathBuf> {
    dir(DOS_INSTALL_VAR)
}

fn dir(var: &str) -> Option<PathBuf> {
    match std::env::var(var) {
        Ok(v) if Path::new(&v).is_dir() => Some(PathBuf::from(v)),
        Ok(v) if !v.is_empty() => {
            eprintln!("{var} is set to {v:?}, which is not a directory - ignoring it");
            None
        }
        _ => local_path(var),
    }
}

pub fn local_path(var: &str) -> Option<PathBuf> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(LOCAL_PATHS);
    let text = std::fs::read_to_string(file).ok()?;
    text.lines()
        .filter_map(|l| l.split_once('='))
        .filter(|(k, _)| k.trim() == var)
        .map(|(_, v)| PathBuf::from(v.trim()))
        .find(|p| p.is_dir())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Fixture,
    Install,
}

pub struct SaveFile {
    pub name: String,
    pub path: PathBuf,
    pub origin: Origin,
    pub save: Save,
}

impl SaveFile {
    /// `g_turnPhase == 1` (`0x00569584`), where every autosave is written; a File > Save in play keeps the live phase.
    pub fn at_turn_boundary(&self) -> bool {
        self.save.globals().is_ok_and(|g| g.turn_phase == 1)
    }

    pub fn label(&self) -> String {
        match self.origin {
            Origin::Fixture => format!("fixture {}", self.name),
            Origin::Install => format!("install {} (volatile)", self.name),
        }
    }
}

pub enum FixtureState {
    Ready(Box<Save>),
    Absent(String),
    WrongGame(String),
}

pub fn current_test() -> String {
    std::thread::current().name().unwrap_or("<test>").to_string()
}

#[macro_export]
macro_rules! skip {
    ($($arg:tt)*) => {{
        eprintln!("SKIP {}: {}", $crate::current_test(), format!($($arg)*));
        return;
    }};
}

#[macro_export]
macro_rules! install {
    () => {
        match $crate::install_dir() {
            Some(d) => d,
            None => $crate::skip!(
                "no game install ({} unset and the default is absent)",
                $crate::INSTALL_VAR
            ),
        }
    };
}

#[macro_export]
macro_rules! executable {
    () => {
        match $crate::executable() {
            Some(e) => e,
            None => $crate::skip!("no Lords2.exe to read ({} unset)", $crate::INSTALL_VAR),
        }
    };
}

#[macro_export]
macro_rules! saves {
    () => {{
        let found = $crate::every_available_save();
        if found.is_empty() {
            $crate::skip!(
                "no save files reachable (neither {} nor {} yields one)",
                $crate::INSTALL_VAR,
                $crate::FIXTURES_VAR
            );
        }
        found
    }};
}

#[macro_export]
macro_rules! england {
    () => {
        match $crate::england_turn1() {
            $crate::FixtureState::Ready(s) => *s,
            $crate::FixtureState::Absent(why) => $crate::skip!("{why}"),
            $crate::FixtureState::WrongGame(why) => panic!("{why}"),
        }
    };
}

#[macro_export]
macro_rules! fixture {
    ($name:expr) => {
        match $crate::fixture_save($name) {
            Ok(s) => s,
            Err(why) => $crate::skip!("{why}"),
        }
    };
}

