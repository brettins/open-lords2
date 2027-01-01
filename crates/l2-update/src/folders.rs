use std::path::{Path, PathBuf};
use std::process::Command;

/// The player's Downloads folder, if there is one.
#[cfg(not(windows))]
pub fn downloads() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").filter(|h| !h.is_empty())?);
    let config = std::env::var_os("XDG_CONFIG_HOME").filter(|c| !c.is_empty()).map_or(home.join(".config"), PathBuf::from);
    let named = std::fs::read_to_string(config.join("user-dirs.dirs")).ok().and_then(|t| xdg(&t, &home));
    named.into_iter().chain([home.join("Downloads"), home.clone()]).find(|d| d.is_dir())
}

/// user-dirs.dirs(5): `XDG_DOWNLOAD_DIR="$HOME/Téléchargements"`, or an absolute path.
#[cfg(not(windows))]
fn xdg(text: &str, home: &Path) -> Option<PathBuf> {
    let v = text.lines().find_map(|l| l.trim().strip_prefix("XDG_DOWNLOAD_DIR="))?.trim().trim_matches('"');
    match v.strip_prefix("$HOME") {
        Some(rest) => Some(home.join(rest.trim_start_matches('/'))),
        None => v.starts_with('/').then(|| PathBuf::from(v)),
    }
}

#[cfg(windows)]
pub fn downloads() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath};
    // SAFETY: the call fills `p` with a NUL-ended string or leaves it null; either is freed here.
    unsafe {
        let mut p: *mut u16 = std::ptr::null_mut();
        let ok = SHGetKnownFolderPath(&FOLDERID_Downloads, 0, 0, &mut p) == 0 && !p.is_null();
        let found = ok.then(|| {
            let n = (0..).take_while(|&i| *p.add(i) != 0).count();
            PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, n)))
        });
        CoTaskMemFree(p.cast());
        found.filter(|d| d.is_dir())
    }
}

/// Opens the folder that holds `file`, with the file marked where the system can.
pub fn show(file: &Path) {
    let folder = file.parent().unwrap_or(file);
    let mut c = if cfg!(windows) {
        let mut c = Command::new("explorer");
        c.arg(folder);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg("-R").arg(file);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(folder);
        c
    };
    if let Err(e) = c.spawn() {
        eprintln!("update: {}: {e}", folder.display());
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn the_downloads_folder_is_read_in_any_language() {
        let home = Path::new("/home/a");
        let text = "# c\nXDG_DESKTOP_DIR=\"$HOME/Bureau\"\nXDG_DOWNLOAD_DIR=\"$HOME/Téléchargements\"\n";
        assert_eq!(xdg(text, home).as_deref(), Some(Path::new("/home/a/Téléchargements")));
        assert_eq!(xdg("XDG_DOWNLOAD_DIR=\"/data/dl\"", home).as_deref(), Some(Path::new("/data/dl")));
        assert_eq!(xdg("", home), None);
    }
}
