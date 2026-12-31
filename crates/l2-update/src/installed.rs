//! The version Windows shows under *Installed apps*. The setup wrote it (`tools/run/setup.iss`);
//! an update swaps the files without running the setup again.

use crate::Version;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::System::Registry::{RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ};

/// Inno Setup's key: `AppId` and `_is1`.
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{8F1B7C52-5E7A-4F0B-9A43-6C2D7E0B1A11}_is1";

/// Text as Windows takes it, ended by NUL.
pub fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s).encode_wide().chain([0]).collect()
}

/// Only when the setup installed this very folder; a portable copy has no entry to correct.
pub fn note(folder: &Path, version: Version) {
    let (key, version) = (wide(KEY), wide(&version.to_string()));
    if location(&key).is_some_and(|l| same(&l, folder)) {
        // SAFETY: both strings end in NUL, and the length is the value's own in bytes.
        unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), wide("DisplayVersion").as_ptr(), REG_SZ, version.as_ptr().cast(), version.len() as u32 * 2);
        }
    }
}

fn location(key: &[u16]) -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let mut bytes = std::mem::size_of_val(&buf) as u32;
    // SAFETY: `buf` is `bytes` long; the call writes no more and ends the text with NUL.
    let code = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), wide("InstallLocation").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut bytes)
    };
    let text = String::from_utf16_lossy(&buf[..(bytes as usize / 2).saturating_sub(1).min(buf.len())]);
    (code == 0 && !text.is_empty()).then(|| PathBuf::from(text))
}

fn same(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}
