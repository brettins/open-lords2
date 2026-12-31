//! The swap and the way back. The old process does both: it stays until the new version has
//! shown its first picture, and puts its own file back if that version ends before then.

use crate::place::Kind;
use crate::stage::{Staged, STARTED};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use std::{fs, io, thread};

/// What the old version tells the new: the file to make once it runs. A later version must keep
/// both names, since the version before it sets them.
pub const MARK_VAR: &str = "OPEN_LORDS2_UPDATE_STARTED";
/// What a version put back is told: the version that did not start.
pub const FAILED_VAR: &str = "OPEN_LORDS2_UPDATE_FAILED";

/// A new version still running after this long is left alone: it may be waiting on a dialog.
const PATIENCE: Duration = Duration::from_secs(180);

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The new version runs; this process has nothing left to do.
    Handed,
    /// The old version is in its place again.
    PutBack,
}

impl Staged {
    fn old(&self) -> PathBuf {
        self.stage.dir.join("old")
    }

    /// Swaps the new version in, starts it with `args` and waits for its first picture.
    pub fn install(self, args: &[OsString]) -> Outcome {
        if let Err(e) = self.swap() {
            eprintln!("update: {e}");
            self.stage.discard();
            return Outcome::PutBack;
        }
        if self.starts(args) {
            self.settle();
            return Outcome::Handed;
        }
        match self.back() {
            Ok(()) => self.stage.discard(),
            // The folder stays: it holds the old version.
            Err(e) => eprintln!("update: the old version is in {}: {e}", self.old().display()),
        }
        Outcome::PutBack
    }

    fn swap(&self) -> io::Result<()> {
        let (target, old) = (&self.stage.place.target, self.old());
        if self.stage.place.kind == Kind::Linux {
            // One rename over the old name: a power cut leaves one version or the other.
            if fs::hard_link(target, &old).is_err() {
                fs::copy(target, &old)?;
            }
            return fs::rename(&self.fresh, target);
        }
        // Windows lets a running exe be renamed, not overwritten; a Mac's folder cannot be
        // renamed over. Two renames, so there is an instant with neither in place.
        patiently(|| fs::rename(target, &old))?;
        patiently(|| fs::rename(&self.fresh, target)).inspect_err(|_| {
            let _ = patiently(|| fs::rename(&old, target));
        })
    }

    fn back(&self) -> io::Result<()> {
        let (target, old) = (&self.stage.place.target, self.old());
        if self.stage.place.kind != Kind::Linux {
            patiently(|| fs::rename(target, self.stage.dir.join("failed")))?;
        }
        patiently(|| fs::rename(&old, target))
    }

    fn starts(&self, args: &[OsString]) -> bool {
        let mark = self.stage.dir.join(STARTED);
        let mut child = match command(&self.stage.place.program(), args).env(MARK_VAR, &mark).spawn() {
            Ok(c) => c,
            Err(e) => {
                eprintln!("update: {e}");
                return false;
            }
        };
        let since = Instant::now();
        while !mark.exists() && since.elapsed() < PATIENCE {
            match child.try_wait() {
                // The player closed it before its first picture: it ran.
                Ok(Some(status)) => return status.success() || mark.exists(),
                _ => thread::sleep(Duration::from_millis(50)),
            }
        }
        true
    }

    /// The other files of the Windows download (licence, notes, icon), then the working folder.
    /// A running exe cannot be deleted on Windows: `sweep` does that at the next start.
    fn settle(&self) {
        if self.stage.place.kind == Kind::Windows {
            for e in fs::read_dir(self.stage.dir.join("new")).into_iter().flatten().flatten() {
                let _ = fs::copy(e.path(), self.stage.place.folder().join(e.file_name()));
            }
            #[cfg(windows)]
            crate::installed::note(self.stage.place.folder(), self.version);
        }
        if self.stage.dir.join(STARTED).exists() {
            let _ = fs::remove_dir_all(&self.stage.dir);
        }
    }
}

/// `program` without this process's own AppImage variables, which its runtime sets afresh.
pub fn command(program: &Path, args: &[OsString]) -> Command {
    let mut c = Command::new(program);
    c.args(args);
    for v in ["APPDIR", "APPIMAGE", "ARGV0", "OWD", MARK_VAR, FAILED_VAR] {
        c.env_remove(v);
    }
    c
}

/// A virus scanner can hold a new file for a moment.
fn patiently(mut f: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    let tries = if cfg!(windows) { 50 } else { 1 };
    for _ in 1..tries {
        if f().is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    f()
}
