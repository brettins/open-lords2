use super::*;

const BASE: &str = "https://github.com/brettins/open-lords2/releases/download/";

/// The four files of a real release, named as `tools/run/package*` name them.
fn release(tag: &str, extra: &str) -> String {
    let files = [
        format!("open-lords2-{tag}-macos.dmg"),
        format!("open-lords2-{tag}-setup.exe"),
        format!("open-lords2-{tag}-windows-portable.zip"),
        format!("Open-Lords2-{tag}-x86_64.AppImage"),
    ];
    let assets: Vec<String> = files
        .iter()
        .map(|n| format!(r#"{{"name":"{n}","size":5,"digest":"sha256:{}","browser_download_url":"{BASE}{tag}/{n}"}}"#, "ab".repeat(32)))
        .collect();
    format!(r#"{{"tag_name":"{tag}",{extra}"assets":[{}]}}"#, assets.join(","))
}

fn have(s: &str) -> Version {
    Version::parse(s).unwrap()
}

/// Ablation: `swap_file` and `by_hand_file` in `newest`, exchanged.
#[test]
fn each_system_gets_its_own_file() {
    let json = release("v0.4.2", "");
    for (kind, swap, by_hand) in [
        (Kind::Windows, "open-lords2-v0.4.2-windows-portable.zip", "open-lords2-v0.4.2-setup.exe"),
        (Kind::Linux, "Open-Lords2-v0.4.2-x86_64.AppImage", "Open-Lords2-v0.4.2-x86_64.AppImage"),
        (Kind::Mac, "open-lords2-v0.4.2-macos.dmg", "open-lords2-v0.4.2-macos.dmg"),
    ] {
        let o = newest(&json, have("0.4.1"), kind, BASE).unwrap();
        assert_eq!((o.swap.name.as_str(), o.by_hand.name.as_str()), (swap, by_hand));
        assert_eq!(o.swap.sha256, [0xab; 32]);
    }
}

fn offered(list: &str, h: &str) -> Option<String> {
    newest(list, have(h), Kind::Linux, BASE).map(|o| o.version.to_string())
}

const EARLY: &str = r#""prerelease":true,"#;

/// Ablation: `version <= have`, `early &&` and its two halves in `newest`, each in turn.
#[test]
fn a_player_on_a_finished_version_is_never_offered_a_candidate() {
    let list = format!("[{},{},{}]", release("v0.4.3-rc.1", EARLY), release("nightly", EARLY), release("v0.4.2", ""));
    assert_eq!(offered(&list, "0.4.1").as_deref(), Some("0.4.2"));
    assert_eq!(offered(&list, "0.4.2"), None);
    assert_eq!(offered(&list, "0.5.0"), None);
    assert_eq!(offered(&release("v0.4.3-rc.1", ""), "0.4.2"), None, "by its tag alone");
    assert_eq!(offered(&release("v0.4.3", EARLY), "0.4.2"), None, "by GitHub's mark alone");
}

/// Ablation: `finished` in `newest`.
#[test]
fn a_player_on_a_candidate_is_offered_the_next_one_and_then_the_finished_version() {
    let (rc2, done, next) = (release("v0.4.2-rc.2", EARLY), release("v0.4.2", ""), release("v0.4.3-rc.1", EARLY));
    assert_eq!(offered(&format!("[{rc2}]"), "0.4.2-rc.1").as_deref(), Some("0.4.2-rc.2"));
    assert_eq!(offered(&format!("[{done},{rc2}]"), "0.4.2-rc.2").as_deref(), Some("0.4.2"));
    assert_eq!(offered(&format!("[{next},{done},{rc2}]"), "0.4.2-rc.2").as_deref(), Some("0.4.2"), "before the next version's candidate");
    assert_eq!(offered(&format!("[{rc2}]"), "0.4.2-rc.2"), None);
}

/// Ablation: each test in `asset`, in turn.
#[test]
fn a_release_is_not_offered_when_its_file_cannot_be_checked() {
    let good = release("v0.4.2", "");
    let ok = |j: &str| newest(j, have("0.4.1"), Kind::Linux, BASE).is_some();
    assert!(ok(&good));
    assert!(!ok(&release("v0.4.2", r#""draft":true,"#)));
    assert!(!ok(&good.replace("\"digest\"", "\"other\"")), "no digest");
    assert!(!ok(&good.replace("sha256:ab", "sha256:zz")), "a digest that is not hex");
    assert!(!ok(&good.replace(BASE, "https://example.com/")), "another site");
    assert!(!ok(&good.replace("AppImage\",\"size\":5", "AppImage\",\"size\":999999999999")), "too large");
    assert!(!ok(&good.replace("\"name\":\"Open", "\"name\":\"../Open")), "a path in the name");
    assert!(!ok(&good.replace("x86_64.AppImage", "arm.AppImage")), "not published for this system");
    assert!(!ok("<html>sign in to the hotel's wifi</html>"));
}
