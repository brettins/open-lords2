//! The working folder beside the game: the download, the new copy, and the old one until the new
//! one has started. On the game's own disk, so each swap is a rename.

use crate::place::{Kind, Place, EXE};
use crate::Version;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const PREFIX: &str = ".open-lords2-update-";
/// Made by the new version once it shows its first picture. A later version must keep the name:
/// the old one waits for it.
pub const STARTED: &str = "started";
const IMAGE: &str = "image";
const OLD_ENOUGH: Duration = Duration::from_secs(24 * 3600);

#[derive(Debug)]
pub struct Stage {
    pub place: Place,
    pub dir: PathBuf,
}

/// A checked new version, unpacked and not yet in place.
#[derive(Debug)]
pub struct Staged {
    pub stage: Stage,
    pub fresh: PathBuf,
    pub version: Version,
}

impl Stage {
    /// Fails where the game may not write to its folder.
    pub fn new(place: Place) -> io::Result<Stage> {
        let dir = Stage::folder(&place);
        remove(&place, &dir);
        fs::create_dir(&dir)?;
        Ok(Stage { place, dir })
    }

    pub fn folder(place: &Place) -> PathBuf {
        place.folder().join(format!("{PREFIX}{}", std::process::id()))
    }

    pub fn download(&self) -> PathBuf {
        self.dir.join("download")
    }

    pub fn discard(self) {
        remove(&self.place, &self.dir);
    }

    /// Unpacks the checked download. On a fault nothing outside the working folder has changed.
    pub fn unpack(self, version: Version) -> Result<Staged, String> {
        let made = match self.place.kind {
            Kind::Windows => unzip(&self.download(), &self.dir),
            Kind::Linux => executable(&self.download()),
            Kind::Mac => disk_image(&self.download(), &self.dir),
        };
        match made {
            Ok(fresh) => Ok(Staged { stage: self, fresh, version }),
            Err(e) => {
                self.discard();
                Err(e)
            }
        }
    }
}

/// A disk image still mounted in the folder would keep it there.
pub fn remove(place: &Place, dir: &Path) {
    let image = dir.join(IMAGE);
    if place.kind == Kind::Mac && image.exists() {
        let _ = run("hdiutil", &["detach".as_ref(), "-force".as_ref(), image.as_os_str()]);
    }
    let _ = fs::remove_dir_all(dir);
}

fn executable(file: &Path) -> Result<PathBuf, String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(file, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    Ok(file.to_path_buf())
}

/// `package.ps1`'s zip is flat; a name with a folder in it is refused.
fn unzip(file: &Path, dir: &Path) -> Result<PathBuf, String> {
    let s = |e: io::Error| e.to_string();
    let to = dir.join("new");
    fs::create_dir(&to).map_err(s)?;
    let mut zip = zip::ZipArchive::new(fs::File::open(file).map_err(s)?).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().to_string();
        if name.contains(['/', '\\', ':']) || name.starts_with('.') {
            return Err(format!("{name:?} in the download is not a plain file name"));
        }
        let mut out = fs::File::create(to.join(&name)).map_err(s)?;
        io::copy(&mut entry, &mut out).map_err(s)?;
        out.sync_all().map_err(s)?;
    }
    let exe = to.join("l2-game.exe");
    if exe.is_file() { executable(&exe) } else { Err("no l2-game.exe in the download".into()) }
}

/// hdiutil(1), ditto(1) and codesign(1) are in every macOS. `ditto` keeps the signature's files.
fn disk_image(file: &Path, dir: &Path) -> Result<PathBuf, String> {
    let (mount, app) = (dir.join(IMAGE), dir.join("open-lords2.app"));
    fs::create_dir(&mount).map_err(|e| e.to_string())?;
    let at = mount.as_os_str();
    run("hdiutil", &["attach".as_ref(), "-readonly".as_ref(), "-nobrowse".as_ref(), "-noautoopen".as_ref(), "-mountpoint".as_ref(), at, file.as_os_str()])?;
    let copied = run("ditto", &[mount.join("open-lords2.app").as_os_str(), app.as_os_str()]);
    if run("hdiutil", &["detach".as_ref(), at]).is_err() {
        let _ = run("hdiutil", &["detach".as_ref(), "-force".as_ref(), at]);
    }
    copied?;
    run("codesign", &["--verify".as_ref(), "--deep".as_ref(), "--strict".as_ref(), app.as_os_str()])?;
    if app.join("Contents/MacOS").join(EXE).is_file() { Ok(app) } else { Err("no game in the download".into()) }
}

fn run(program: &str, args: &[&std::ffi::OsStr]) -> Result<(), String> {
    let out = std::process::Command::new(program).args(args).output().map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() { Ok(()) } else { Err(format!("{program}: {}", String::from_utf8_lossy(&out.stderr).trim())) }
}

/// Working folders of updates that are over. One without `STARTED` may be another copy's
/// download, or hold the only old version after a power cut, so it stays a day.
/// `mine` is this process's own: the version before it still works there.
pub fn sweep(place: &Place, mine: Option<&Path>) {
    let Ok(all) = fs::read_dir(place.folder()) else { return };
    for e in all.flatten() {
        let ours = e.file_name().to_string_lossy().starts_with(PREFIX);
        let age = || e.metadata().ok()?.modified().ok().and_then(|t| SystemTime::now().duration_since(t).ok());
        if ours && mine.and_then(Path::file_name) != Some(&e.file_name()) && (e.path().join(STARTED).exists() || age().is_some_and(|a| a > OLD_ENOUGH)) {
            remove(place, &e.path());
        }
    }
}
