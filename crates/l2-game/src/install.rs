//! Where the player's copy of the original is. [D] ours: `Lords2.exe` runs from
//! its own directory and never looks for one (`Ini_ReadConfig` `0x0040ECC4`
//! reads sierra.ini for the CD drive and hardware keys, 00400000.c:8352-8410, never an install path).

use std::path::{Path, PathBuf};

pub const DIR_VAR: &str = "LORDS2_DIR";

/// `Assets::load` fails first without it.
pub const REQUIRED: &str = "L2_maps.dat";
pub const ANY_OF: [&str; 2] = ["Lords2.exe", "L2.eng"];

/// [V] `goggame-1207663263.info` in the GOG install; the key holds `path`.
pub const GOG_KEY: &str = r"SOFTWARE\WOW6432Node\GOG.com\Games\1207663263";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Argument,
    Environment,
    Remembered,
    BesideExe,
    Store,
    Common,
    Picked,
}

/// Case-insensitive: the GOG install has `L2_maps.dat`, other copies upper case.
pub fn is_install(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else { return false };
    let names: Vec<String> =
        entries.flatten().map(|e| e.file_name().to_string_lossy().to_ascii_lowercase()).collect();
    let has = |f: &str| names.iter().any(|n| *n == f.to_ascii_lowercase());
    has(REQUIRED) && ANY_OF.iter().any(|f| has(f))
}

/// [I] defaults, none read from an installer: GOG's two, Steam's, and Sierra's
/// `C:\SIERRA\<game>` convention.
pub fn common(program_files_x86: Option<&str>, drive: &str) -> Vec<PathBuf> {
    let root = PathBuf::from(format!("{drive}\\"));
    let pf = program_files_x86.map(PathBuf::from).unwrap_or_else(|| root.join("Program Files (x86)"));
    vec![
        root.join("GOG Games").join("Lords of the Realm II"),
        pf.join("GOG Galaxy").join("Games").join("Lords of the Realm II"),
        pf.join("Steam").join("steamapps").join("common").join("Lords of the Realm II"),
        root.join("SIERRA").join("LORDS2"),
        root.join("Sierra").join("Lords of the Realm II"),
    ]
}

/// [I] Linux defaults, none read from a launcher's config: Steam (Proton),
/// Heroic's and Lutris's default game folders, and a GOG install in the default
/// Wine prefix.
pub fn common_linux(home: &Path) -> Vec<PathBuf> {
    const NAME: &str = "Lords of the Realm II";
    let steam = |root: &str| home.join(root).join("steamapps").join("common").join(NAME);
    vec![
        steam(".local/share/Steam"),
        steam(".steam/steam"),
        steam(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        home.join("Games").join("Heroic").join(NAME),
        home.join("Games").join("lords-of-the-realm-ii").join("drive_c").join("GOG Games").join(NAME),
        home.join(".wine").join("drive_c").join("GOG Games").join(NAME),
        home.join("GOG Games").join(NAME),
    ]
}

/// [D] ours, #313: `<folder>/open-lords2.app/Contents/MacOS/l2-game` -> `<folder>`.
pub fn beside_bundle(exe: &Path) -> Option<PathBuf> {
    let app = exe.ancestors().find(|a| a.extension().is_some_and(|e| e == "app"))?;
    app.parent().map(PathBuf::from)
}

/// The folder a player would call "beside the game".
pub fn exe_dir(exe: &Path) -> Option<PathBuf> {
    beside_bundle(exe).or_else(|| exe.parent().map(PathBuf::from))
}

/// The first candidate that [`is_install`]; order is the caller's.
pub fn first(candidates: impl IntoIterator<Item = (Source, PathBuf)>) -> Option<(Source, PathBuf)> {
    candidates.into_iter().find(|(_, d)| is_install(d))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake(name: &str, files: &[&str]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("l2-install-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for f in files {
            std::fs::write(d.join(f), b"").unwrap();
        }
        d
    }

    #[test]
    fn an_install_needs_the_maps_and_the_exe_or_the_strings() {
        let good = fake("good", &["L2_MAPS.DAT", "L2.eng"]);
        let no_maps = fake("nomaps", &["Lords2.exe", "L2.eng"]);
        let maps_only = fake("mapsonly", &["L2_maps.dat"]);
        assert!(is_install(&good), "names are matched case-insensitively");
        assert!(!is_install(&no_maps), "L2_maps.dat is required");
        assert!(!is_install(&maps_only), "one of Lords2.exe, L2.eng is required");
        assert!(!is_install(&good.join("absent")));
        for d in [good, no_maps, maps_only] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn the_first_valid_candidate_wins_in_the_callers_order() {
        let a = fake("a", &["L2_maps.dat", "Lords2.exe"]);
        let b = fake("b", &["L2_maps.dat", "Lords2.exe"]);
        let bad = fake("bad", &[]);
        let got = first([
            (Source::Argument, bad.clone()),
            (Source::Environment, b.clone()),
            (Source::Remembered, a.clone()),
        ]);
        assert_eq!(got, Some((Source::Environment, b.clone())));
        assert_eq!(first([(Source::Argument, bad.clone())]), None);
        for d in [a, b, bad] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn the_linux_list_is_under_home_and_names_steam_and_heroic() {
        let c = common_linux(Path::new("/home/p"));
        assert!(c.iter().all(|d| d.starts_with("/home/p")));
        assert!(c.contains(&PathBuf::from("/home/p/.local/share/Steam/steamapps/common/Lords of the Realm II")));
        assert!(c.contains(&PathBuf::from("/home/p/Games/Heroic/Lords of the Realm II")));
    }

    /// #313. Ablation: `beside_bundle(exe).or_else(` in `exe_dir`.
    #[test]
    fn beside_a_mac_bundle_is_the_folder_holding_the_app() {
        let exe = Path::new("/Users/p/Games/open-lords2.app/Contents/MacOS/l2-game");
        assert_eq!(exe_dir(exe), Some(PathBuf::from("/Users/p/Games")));
        assert_eq!(beside_bundle(Path::new("/opt/l2/l2-game")), None);
        assert_eq!(exe_dir(Path::new("/opt/l2/l2-game")), Some(PathBuf::from("/opt/l2")));
    }

    // Windows paths: on Linux `PathBuf::from(r"D:\PF86\Steam")` is one component.
    #[test]
    #[cfg(windows)]
    fn the_common_list_names_gog_steam_and_sierra() {
        let c = common(Some(r"D:\PF86"), "C:");
        assert!(c.contains(&PathBuf::from(r"C:\").join("GOG Games").join("Lords of the Realm II")));
        assert!(c.contains(&PathBuf::from(r"D:\PF86\Steam\steamapps\common\Lords of the Realm II")));
        assert!(c.contains(&PathBuf::from(r"C:\SIERRA\LORDS2")));
    }
}
