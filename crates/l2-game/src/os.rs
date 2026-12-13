//! Message boxes, the folder picker and the registry. [D] ours: the original's own
//! message boxes are its DirectDraw failures, not these.

#[cfg(windows)]
mod imp {
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use windows_sys::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    use windows_sys::Win32::UI::Shell::{BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, MessageBoxW, IDOK, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MB_OKCANCEL,
    };

    // windows-sys 0.52 gates these behind a feature it does not publish.
    #[allow(non_snake_case)]
    #[repr(C)]
    struct BROWSEINFOW {
        hwndOwner: isize,
        pidlRoot: *const core::ffi::c_void,
        pszDisplayName: *mut u16,
        lpszTitle: *const u16,
        ulFlags: u32,
        lpfn: Option<unsafe extern "system" fn(isize, u32, isize, isize) -> i32>,
        lParam: isize,
        iImage: i32,
    }

    #[allow(non_snake_case)]
    #[repr(C)]
    struct OPENFILENAMEW {
        lStructSize: u32,
        hwndOwner: isize,
        hInstance: isize,
        lpstrFilter: *const u16,
        lpstrCustomFilter: *mut u16,
        nMaxCustFilter: u32,
        nFilterIndex: u32,
        lpstrFile: *mut u16,
        nMaxFile: u32,
        lpstrFileTitle: *mut u16,
        nMaxFileTitle: u32,
        lpstrInitialDir: *const u16,
        lpstrTitle: *const u16,
        Flags: u32,
        nFileOffset: u16,
        nFileExtension: u16,
        lpstrDefExt: *const u16,
        lCustData: isize,
        lpfnHook: Option<unsafe extern "system" fn(isize, u32, usize, isize) -> usize>,
        lpTemplateName: *const u16,
        pvReserved: *mut core::ffi::c_void,
        dwReserved: u32,
        FlagsEx: u32,
    }

    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(ofn: *mut OPENFILENAMEW) -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn SHBrowseForFolderW(bi: *const BROWSEINFOW) -> *mut core::ffi::c_void;
        fn SHGetPathFromIDListW(pidl: *const core::ffi::c_void, path: *mut u16) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain([0]).collect()
    }

    fn from_wide(b: &[u16]) -> String {
        String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
    }

    pub fn error(title: &str, text: &str) {
        let (t, c) = (wide(text), wide(title));
        unsafe { MessageBoxW(0, t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONERROR) };
    }

    pub fn ask(title: &str, text: &str) -> bool {
        let (t, c) = (wide(text), wide(title));
        unsafe { MessageBoxW(0, t.as_ptr(), c.as_ptr(), MB_OKCANCEL | MB_ICONINFORMATION) == IDOK }
    }

    pub fn pick_folder(title: &str) -> Option<PathBuf> {
        let t = wide(title);
        let mut name = [0u16; 260];
        let info = BROWSEINFOW {
            hwndOwner: 0,
            pidlRoot: std::ptr::null(),
            pszDisplayName: name.as_mut_ptr(),
            lpszTitle: t.as_ptr(),
            ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
            lpfn: None,
            lParam: 0,
            iImage: 0,
        };
        unsafe {
            CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
            let pidl = SHBrowseForFolderW(&info);
            if pidl.is_null() {
                return None;
            }
            let mut path = [0u16; 1024];
            let ok = SHGetPathFromIDListW(pidl, path.as_mut_ptr());
            CoTaskMemFree(pidl as *const _);
            (ok != 0).then(|| PathBuf::from(from_wide(&path)))
        }
    }

    /// OFN_EXPLORER | OFN_ALLOWMULTISELECT | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR.
    const OPEN_FLAGS: u32 = 0x80000 | 0x200 | 0x1000 | 0x800 | 0x8;

    pub fn pick_files(title: &str) -> super::Picked {
        let t = wide(title);
        let filter: Vec<u16> = "Maps\0*.l2map;L2_maps.dat\0All files\0*.*\0\0".encode_utf16().collect();
        let mut buf = vec![0u16; 512 * 1024];
        let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = unsafe { GetForegroundWindow() } as isize;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.nFilterIndex = 1;
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.lpstrTitle = t.as_ptr();
        ofn.Flags = OPEN_FLAGS;
        if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
            return super::Picked::Cancelled;
        }
        let end = buf.windows(2).position(|w| w == [0, 0]).unwrap_or(buf.len());
        let parts: Vec<String> = buf[..end].split(|&c| c == 0).map(String::from_utf16_lossy).collect();
        super::Picked::Files(super::join_multi(&parts))
    }

    pub fn registry_path(key: &str, value: &str) -> Option<PathBuf> {
        let (k, v) = (wide(key), wide(value));
        let mut buf = [0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let rc = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                k.as_ptr(),
                v.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut len,
            )
        };
        (rc == 0).then(|| PathBuf::from(from_wide(&buf)))
    }
}

/// [D] ours: the desktop's own dialog tool, `kdialog` first under KDE, else
/// `zenity` first. Neither installed: stderr, and `notice` for the first run (#322).
#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    use std::path::PathBuf;
    use std::process::{Command, Output};

    fn tools() -> [&'static str; 2] {
        let kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.to_ascii_uppercase().contains("KDE"));
        if kde { ["kdialog", "zenity"] } else { ["zenity", "kdialog"] }
    }

    /// #322: neither tool on `PATH`; `launch::pick` then draws `notice` itself.
    pub fn dialogs() -> bool {
        let path = std::env::var_os("PATH").unwrap_or_default();
        std::env::split_paths(&path).any(|d| tools().iter().any(|t| d.join(t).is_file()))
    }

    /// [D] exit 0 is OK, 1 Cancel; any other (no display) tries the next tool.
    fn run(args: impl Fn(&str) -> Vec<String>) -> Option<Output> {
        tools().into_iter().find_map(|t| {
            let o = Command::new(t).args(args(t)).output().ok()?;
            matches!(o.status.code(), Some(0 | 1)).then_some(o)
        })
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|a| a.to_string()).collect()
    }

    fn error_args(t: &str, title: &str, text: &str) -> Vec<String> {
        match t {
            "kdialog" => s(&["--title", title, "--error", text]),
            _ => s(&["--error", "--no-wrap", "--title", title, "--text", text]),
        }
    }

    /// Not waited on: a crash or fatal error exits at once and the box outlives it.
    pub fn error(title: &str, text: &str) {
        eprintln!("{title}: {text}");
        tools().into_iter().find(|t| Command::new(t).args(error_args(t, title, text)).spawn().is_ok());
    }

    /// #313: waited on; `launch::pick` opens the chooser again behind it.
    pub fn tell(title: &str, text: &str) {
        eprintln!("{title}: {text}");
        run(|t| error_args(t, title, text));
    }

    pub fn ask(title: &str, text: &str) -> bool {
        let out = run(|t| match t {
            "kdialog" => s(&["--title", title, "--continuecancel", text]),
            _ => s(&["--question", "--no-wrap", "--title", title, "--text", text, "--ok-label", "OK", "--cancel-label", "Cancel"]),
        });
        out.is_some_and(|o| o.status.success())
    }

    pub fn pick_folder(title: &str) -> Option<PathBuf> {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/".into());
        let out = run(|t| match t {
            "kdialog" => s(&["--title", title, "--getexistingdirectory", &home]),
            _ => s(&["--file-selection", "--directory", "--title", title]),
        })?;
        let path = String::from_utf8_lossy(&out.stdout).trim_end_matches('\n').to_string();
        (out.status.success() && !path.is_empty()).then(|| PathBuf::from(path))
    }

    pub fn pick_files(title: &str) -> super::Picked {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/".into());
        let downloads = format!("{home}/Downloads");
        let home = if std::path::Path::new(&downloads).is_dir() { downloads } else { home };
        let Some(out) = run(|t| match t {
            "kdialog" => s(&["--title", title, "--multiple", "--separate-output", "--getopenfilename", &home,
                "*.l2map *.L2MAP L2_maps.dat L2_MAPS.DAT|Maps\n*|All files"]),
            _ => s(&["--file-selection", "--multiple", "--separator=\n", "--title", title, &format!("--filename={home}/"),
                "--file-filter=Maps | *.l2map *.L2MAP L2_maps.dat L2_MAPS.DAT", "--file-filter=All files | *"]),
        }) else {
            return super::Picked::NoPicker;
        };
        let files: Vec<PathBuf> = String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
        if !out.status.success() || files.is_empty() {
            return super::Picked::Cancelled;
        }
        super::Picked::Files(files)
    }

    pub fn registry_path(_: &str, _: &str) -> Option<PathBuf> {
        None
    }
}

#[cfg(target_os = "macos")]
#[path = "os_mac.rs"]
mod imp;

pub use imp::*;

/// A message the caller follows with another dialog. `MessageBoxW` blocks, so
/// `error` already waits here.
#[cfg(windows)]
pub fn tell(title: &str, text: &str) {
    error(title, text)
}

/// #100: `LORDS2_PICK`, newline-separated paths, answers in place of the dialog for scripted runs.
pub fn pick_map_files() -> Picked {
    match std::env::var("LORDS2_PICK") {
        Ok(list) => Picked::Files(list.lines().filter(|l| !l.is_empty()).map(Into::into).collect()),
        Err(_) => pick_files("Import maps"),
    }
}

/// #100: what the map picker answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    Files(Vec<std::path::PathBuf>),
    Cancelled,
    NoPicker,
}

/// `GetOpenFileNameW` with `OFN_ALLOWMULTISELECT`: one full path, or the folder then names.
#[cfg_attr(not(windows), allow(dead_code))]
fn join_multi(parts: &[String]) -> Vec<std::path::PathBuf> {
    match parts {
        [] => Vec::new(),
        [one] => vec![one.into()],
        [dir, names @ ..] => names.iter().map(|n| std::path::Path::new(dir).join(n)).collect(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_multiple_pick_is_the_folder_then_its_names() {
        let p = |s: &str| std::path::PathBuf::from(s);
        assert_eq!(super::join_multi(&["/m/Venice.l2map".into()]), vec![p("/m/Venice.l2map")]);
        assert_eq!(super::join_multi(&["/m".into(), "a.l2map".into(), "b.l2map".into()]), vec![p("/m/a.l2map"), p("/m/b.l2map")]);
    }
}
