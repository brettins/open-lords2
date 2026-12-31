//! A running program replaces its own file, on the system the test runs on. The programs are
//! copies of this test: `old_copy` updates itself to one that runs `new_copy`.
//! macOS refuses a copy changed after signing, so its test builds a small signed `.app` instead.

#[path = "update/server.rs"]
mod server;

use l2_update::{Kind, Outcome, Place, State, Updater, Version, MARK_VAR};
use server::{Answer, Server};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

/// As in `update/main.rs`: Linux refuses to run a file another test's child still has open.
#[cfg(not(target_os = "macos"))]
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("l2-running-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn ready(u: &Updater) {
    let until = |want: fn(&State) -> bool| {
        for _ in 0..2000 {
            if want(&u.state()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("still {:?}", u.state());
    };
    until(|s| matches!(s, State::Out(_)));
    u.start();
    until(|s| !matches!(s, State::Downloading { .. }));
    assert!(matches!(u.state(), State::Ready(_)), "{:?}", u.state());
}

#[cfg(not(target_os = "macos"))]
fn a_running_copy_updates_itself(name: &str, new_one: &str, want: Outcome, original: bool) {
    use std::io::Write;
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = folder(name);
    let old = fs::read(std::env::current_exe().unwrap()).unwrap();
    let new = [&old[..], b"the new one"].concat();
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (file, bytes) in [("l2-game.exe", &new[..]), ("README.txt", b"new notes")] {
        zip.start_file(file, zip::write::SimpleFileOptions::default().unix_permissions(0o755)).unwrap();
        zip.write_all(bytes).unwrap();
    }
    let server = Server::new(zip.finish().unwrap().into_inner(), Answer::Whole);
    let exe = dir.join("l2-game.exe");
    fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
    fs::write(dir.join("README.txt"), "old notes").unwrap();
    fs::write(dir.join("PRIVACY.txt"), "").unwrap();
    fs::write(dir.join("network.ini"), "relay=").unwrap();
    if original {
        fs::write(dir.join("Lords2.exe"), "").unwrap();
    }
    let out = Command::new(&exe)
        .args(["old_copy", "--exact", "--ignored", "--nocapture"])
        .env("L2T_API", server.source().api.trim_end_matches("/repo"))
        .env("L2T_NEW", new_one)
        .output()
        .unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(new_one == "new_copy" || said.contains("the new one ran"), "{said}");
    assert!(out.status.success() && said.contains(&format!("outcome {want:?}")), "{said}");
    let handed = want == Outcome::Handed;
    assert!(fs::read(&exe).unwrap() == if handed { &new[..] } else { &old[..] }, "{said}");
    assert_eq!(fs::read_to_string(dir.join("README.txt")).unwrap(), if handed && !original { "new notes" } else { "old notes" });
    assert_eq!(fs::read_to_string(dir.join("network.ini")).unwrap(), "relay=", "the player's own file");
    // The exe that was running goes at the next start on Windows.
    l2_update::sweep(&Place { kind: Kind::Windows, target: exe }, None);
    let mut left: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    left.retain(|f| f != "Lords2.exe");
    left.sort();
    assert_eq!(left, ["PRIVACY.txt", "README.txt", "l2-game.exe", "network.ini"]);
    let _ = fs::remove_dir_all(&dir);
}

/// Ablation: `mine` in `sweep`: the old version misses the mark and finds nothing to put back.
#[cfg(not(target_os = "macos"))]
#[test]
fn a_running_exe_is_replaced() {
    a_running_copy_updates_itself("good", "new_copy", Outcome::Handed, false);
}

/// Ablation: `ours_alone` in `Staged::settle`, by its `lords2.exe`.
#[cfg(not(target_os = "macos"))]
#[test]
fn the_original_games_readme_is_left_alone() {
    a_running_copy_updates_itself("beside", "new_copy", Outcome::Handed, true);
}

/// Ablation: `back` in `Staged::install`.
#[cfg(not(target_os = "macos"))]
#[test]
fn a_running_exe_comes_back_when_the_new_one_crashes() {
    a_running_copy_updates_itself("crash", "new_copy_that_crashes", Outcome::PutBack, false);
}

#[test]
#[ignore = "run by the tests above, from the copy that is replaced"]
fn old_copy() {
    let Ok(api) = std::env::var("L2T_API") else { return };
    let place = Place { kind: Kind::Windows, target: std::env::current_exe().unwrap() };
    let source = l2_update::Source::local(&api).unwrap();
    let u = Updater::look(source, place, Version::parse("0.4.1").unwrap());
    ready(&u);
    let new = std::env::var("L2T_NEW").unwrap();
    let args = [new.as_str(), "--exact", "--ignored"].map(Into::into);
    println!("outcome {:?}", u.take().unwrap().install(&args));
}

#[test]
#[ignore = "started by old_copy"]
fn new_copy() {
    if let Some(mark) = std::env::var_os(MARK_VAR).map(PathBuf::from) {
        fs::write(&mark, "").unwrap();
        // As the game does, at once and while the old version still works in that folder.
        l2_update::sweep(&Place { kind: Kind::Windows, target: std::env::current_exe().unwrap() }, mark.parent());
        // What happens after the first picture is not the update's: the new version stays.
        std::process::exit(101);
    }
}

#[test]
#[ignore = "started by old_copy"]
fn new_copy_that_crashes() {
    // Past the test's captured output, which an exit loses.
    std::io::Write::write_all(&mut std::io::stdout(), b"the new one ran\n").unwrap();
    std::process::exit(101);
}

/// hdiutil and codesign for real; the programs in the apps are scripts.
#[cfg(target_os = "macos")]
#[test]
fn a_mac_app_is_replaced_from_its_disk_image_and_comes_back_when_the_new_one_crashes() {
    use std::os::unix::fs::PermissionsExt;
    let run = |program: &str, args: &[&str]| {
        let out = Command::new(program).args(args).output().unwrap();
        assert!(out.status.success(), "{program} {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    };
    let app = |at: PathBuf, script: &str| {
        let exe = at.join("Contents/MacOS/l2-game");
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(&exe, script).unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        let plist = "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleExecutable</key><string>l2-game</string><key>CFBundleIdentifier</key><string>test.l2</string></dict></plist>";
        fs::write(at.join("Contents/Info.plist"), plist).unwrap();
        run("codesign", &["--force", "--deep", "--sign", "-", at.to_str().unwrap()]);
    };
    let old = "#!/bin/sh\nexit 0\n";
    for (new, want) in [
        (format!("#!/bin/sh\n: > \"${MARK_VAR}\"\nsleep 1\n"), Outcome::Handed),
        ("#!/bin/sh\nexit 101\n".to_string(), Outcome::PutBack),
    ] {
        let dir = folder("mac");
        app(dir.join("image/open-lords2.app"), &new);
        app(dir.join("game/open-lords2.app"), old);
        let dmg = dir.join("new.dmg");
        run("hdiutil", &["create", "-srcfolder", dir.join("image").to_str().unwrap(), "-format", "UDZO", dmg.to_str().unwrap()]);
        let server = Server::new(fs::read(&dmg).unwrap(), Answer::Whole);
        let place = Place { kind: Kind::Mac, target: dir.join("game/open-lords2.app") };
        let u = Updater::look(server.source(), place, Version::parse("0.4.1").unwrap());
        ready(&u);
        assert_eq!(u.take().unwrap().install(&[]), want);
        let now = fs::read_to_string(dir.join("game/open-lords2.app/Contents/MacOS/l2-game")).unwrap();
        assert_eq!(now, if want == Outcome::Handed { new.as_str() } else { old });
        assert_eq!(fs::read_dir(dir.join("game")).unwrap().count(), 1, "nothing left behind");
        let _ = fs::remove_dir_all(&dir);
    }
}
