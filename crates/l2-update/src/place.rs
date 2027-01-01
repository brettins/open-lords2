//! How this copy was installed, and so what replaces it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Windows,
    Linux,
    Mac,
}

impl Kind {
    /// The ends of the names `tools/run/package.ps1`, `package.sh` and `package-mac.sh` give.
    pub fn swap_file(self) -> &'static str {
        match self {
            Kind::Windows => "-windows-portable.zip",
            Kind::Linux => "-x86_64.AppImage",
            Kind::Mac => "-macos.dmg",
        }
    }

    pub fn by_hand_file(self) -> &'static str {
        match self {
            Kind::Windows => "-setup.exe",
            other => other.swap_file(),
        }
    }
}

/// The one thing on disk that is swapped: `l2-game.exe`, the AppImage, or the Mac's `.app` folder.
/// The setup and the zip install the same files, so both Windows downloads are one kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub kind: Kind,
    pub target: PathBuf,
}

/// The game's own name inside every package.
#[cfg(windows)]
pub const EXE: &str = "l2-game.exe";
#[cfg(not(windows))]
pub const EXE: &str = "l2-game";

impl Place {
    pub fn here() -> Option<Place> {
        let exe = std::env::current_exe().ok()?;
        if cfg!(windows) {
            return (exe.file_name()? == EXE).then_some(Place { kind: Kind::Windows, target: exe });
        }
        if cfg!(target_os = "macos") {
            return mac(&exe);
        }
        appimage(&exe, std::env::var_os("APPDIR"), std::env::var_os("APPIMAGE"))
    }

    pub fn folder(&self) -> &Path {
        self.target.parent().unwrap_or(Path::new("."))
    }

    /// What to start once `target` is in place.
    pub fn program(&self) -> PathBuf {
        match self.kind {
            Kind::Mac => self.target.join("Contents/MacOS").join(EXE),
            _ => self.target.clone(),
        }
    }
}

/// `APPIMAGE` and `APPDIR` are inherited by children: a game started from another program's
/// AppImage must not replace that program.
fn appimage(exe: &Path, appdir: Option<OsString>, file: Option<OsString>) -> Option<Place> {
    let inside = exe.parent()? == Path::new(&appdir?);
    let target = PathBuf::from(file?);
    (inside && target.is_absolute()).then_some(Place { kind: Kind::Linux, target })
}

/// A `.app` on the disk image itself cannot be written; `Stage::new` finds that out. A quarantined
/// one runs from a read-only copy under `AppTranslocation` [I], and that finds the same.
fn mac(exe: &Path) -> Option<Place> {
    let bundle = exe.parent()?.parent()?.parent()?;
    let ours = bundle.extension()? == "app" && exe == bundle.join("Contents/MacOS").join(EXE);
    ours.then(|| Place { kind: Kind::Mac, target: bundle.to_path_buf() })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn an_appimage_is_ours_only_when_the_game_runs_from_inside_it() {
        let os = |s: &str| Some(OsString::from(s));
        let exe = Path::new("/tmp/.mount_x/l2-game");
        let got = appimage(exe, os("/tmp/.mount_x"), os("/home/a/Lords.AppImage")).unwrap();
        assert_eq!(got.target, Path::new("/home/a/Lords.AppImage"));
        assert_eq!(appimage(exe, os("/tmp/.mount_terminal"), os("/opt/Terminal.AppImage")), None);
        assert_eq!(appimage(exe, None, None), None, "a build of one's own");
    }

    #[test]
    fn a_mac_app_is_its_whole_folder() {
        let got = mac(Path::new("/Applications/open-lords2.app/Contents/MacOS/l2-game")).unwrap();
        assert_eq!(got.target, Path::new("/Applications/open-lords2.app"));
        assert_eq!(got.program(), Path::new("/Applications/open-lords2.app/Contents/MacOS/l2-game"));
        assert_eq!(mac(Path::new("/Users/a/open-lords2/target/release/l2-game")), None);
    }
}
