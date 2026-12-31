//! The whole update against a server on this machine. The "AppImage" is a shell script.
#![cfg(unix)]

mod server;

use l2_update::{sweep, Kind, Outcome, Place, Source, State, Updater, Version};
use server::{Answer, Server};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Linux refuses to run a file that any process still has open for writing, and a child started
/// by another test's thread holds copies of this one's.
static ONE: Mutex<()> = Mutex::new(());

const OLD: &str = "#!/bin/sh\nexit 0\n";
const GOOD: &str = "#!/bin/sh\necho \"$@\" > \"$(dirname \"$0\")/args\"\n: > \"$OPEN_LORDS2_UPDATE_STARTED\"\nsleep 1\n";
const CRASHES: &str = "#!/bin/sh\nexit 101\n";

struct Game {
    dir: PathBuf,
    place: Place,
}

impl Game {
    fn new(name: &str) -> Game {
        let dir = std::env::temp_dir().join(format!("l2-update-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("game")).unwrap();
        fs::create_dir_all(dir.join("downloads")).unwrap();
        let target = dir.join("game/Lords.AppImage");
        fs::write(&target, OLD).unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).unwrap();
        Game { place: Place { kind: Kind::Linux, target }, dir }
    }

    fn look(&self, server: &Server, have: &str) -> Updater {
        let mut source = server.source();
        source.folder = Some(self.dir.join("downloads"));
        Updater::look(source, self.place.clone(), Version::parse(have).unwrap())
    }

    fn installed(&self) -> String {
        fs::read_to_string(&self.place.target).unwrap()
    }

    fn files(&self, dir: &str) -> Vec<String> {
        let mut all: Vec<String> = fs::read_dir(self.dir.join(dir)).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        all.sort();
        all
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        let _ = fs::set_permissions(self.dir.join("game"), fs::Permissions::from_mode(0o755));
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn wait(u: &Updater, until: impl Fn(&State) -> bool) -> State {
    let since = Instant::now();
    loop {
        let s = u.state();
        if until(&s) {
            return s;
        }
        assert!(since.elapsed() < Duration::from_secs(20), "still {s:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn settled(s: &State) -> bool {
    !matches!(s, State::Downloading { .. })
}

fn v(s: &str) -> Version {
    Version::parse(s).unwrap()
}

/// Offered, clicked, and as far as it gets.
fn click(game: &Game, server: &Server) -> (Updater, State) {
    let u = game.look(server, "0.4.1");
    wait(&u, |s| *s == State::Out(v("0.4.2")));
    u.start();
    let s = wait(&u, settled);
    (u, s)
}

/// Ablation: the last `if` of `Staged::settle`.
#[test]
fn a_good_update_replaces_the_game_starts_it_and_leaves_nothing_behind() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (game, server) = (Game::new("good"), Server::new(GOOD, Answer::Whole));
    let (u, s) = click(&game, &server);
    assert_eq!(s, State::Ready(v("0.4.2")));
    assert_eq!(game.installed(), OLD, "nothing changes before the restart");
    assert_eq!(u.take().unwrap().install(&["--no-sound".into()]), Outcome::Handed);
    assert_eq!(game.installed(), GOOD);
    assert_eq!(fs::read_to_string(game.dir.join("game/args")).unwrap(), "--no-sound\n");
    assert_eq!(game.files("game"), ["Lords.AppImage", "args"]);
}

/// Ablation: `back` in `Staged::install`.
#[test]
fn a_version_that_crashes_is_taken_out_again() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (game, server) = (Game::new("crash"), Server::new(CRASHES, Answer::Whole));
    let (u, _) = click(&game, &server);
    assert_eq!(u.take().unwrap().install(&[]), Outcome::PutBack);
    assert_eq!(game.installed(), OLD);
    assert_eq!(fs::metadata(&game.place.target).unwrap().permissions().mode() & 0o777, 0o755);
    assert_eq!(game.files("game"), ["Lords.AppImage"]);
}

/// Ablation: the hash comparison, the length comparison, and the status check, each in turn.
#[test]
fn a_changed_or_cut_download_is_thrown_away() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    for (i, answer) in [Answer::Changed, Answer::Cut, Answer::CutWithoutLength, Answer::Longer, Answer::Missing].into_iter().enumerate() {
        let (game, server) = (Game::new(&format!("bad{i}")), Server::new(GOOD, answer));
        let (u, s) = click(&game, &server);
        assert_eq!(s, State::Stopped, "{answer:?}");
        assert!(u.take().is_none());
        assert_eq!(game.installed(), OLD);
        assert_eq!(game.files("game"), ["Lords.AppImage"], "{answer:?}");
        server.now(Answer::Whole);
        u.start();
        assert_eq!(wait(&u, settled), State::Ready(v("0.4.2")), "Retry after {answer:?}");
    }
}

/// Closing the game in the middle of a download or before the restart. Ablation: each half of
/// `Updater::close`.
#[test]
fn closing_the_game_leaves_nothing_of_a_download() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let big = format!("{GOOD}{}", "#".repeat(2 << 20));
    let (game, server) = (Game::new("close"), Server::new(&big, Answer::Slow));
    let u = game.look(&server, "0.4.1");
    wait(&u, |s| *s == State::Out(v("0.4.2")));
    u.start();
    wait(&u, |s| matches!(s, State::Downloading { done: 1.., .. }));
    u.close();
    assert_eq!(game.files("game"), ["Lords.AppImage"]);
    server.now(Answer::Whole);
    u.start();
    wait(&u, |s| matches!(s, State::Ready(_)));
    assert_eq!(game.files("game").len(), 2);
    u.close();
    assert_eq!(game.files("game"), ["Lords.AppImage"]);
}

/// Ablation: `Source::by_hand` in `Updater::get`.
#[test]
fn after_a_refused_swap_the_file_goes_to_downloads() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (game, server) = (Game::new("refused"), Server::new(GOOD, Answer::Whole));
    let source = Source { folder: Some(game.dir.join("downloads")), by_hand: true, ..server.source() };
    let u = Updater::look(source, game.place.clone(), v("0.4.1"));
    wait(&u, |s| *s == State::Out(v("0.4.2")));
    u.start();
    assert!(matches!(wait(&u, settled), State::InDownloads { .. }));
    assert_eq!(game.files("game"), ["Lords.AppImage"]);
}

/// Ablation: the `exists` in `Staged::install`'s fault arm; without it the only old copy goes.
#[test]
fn an_old_version_that_cannot_go_back_is_kept_and_named() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (game, server) = (Game::new("stranded"), Server::new(GOOD, Answer::Whole));
    let (u, _) = click(&game, &server);
    let staged = u.take().unwrap();
    let old = staged.stage.dir.join("old");
    fs::rename(&game.place.target, &old).unwrap();
    assert_eq!(staged.install(&[]), Outcome::Stranded(old.clone()));
    assert_eq!(fs::read_to_string(old).unwrap(), OLD);
}

/// Ablation: `cancel` in `Updater::fetch`.
#[test]
fn cancel_goes_back_to_the_offer() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let big = format!("{GOOD}{}", "#".repeat(2 << 20));
    let (game, server) = (Game::new("cancel"), Server::new(&big, Answer::Slow));
    let u = game.look(&server, "0.4.1");
    wait(&u, |s| *s == State::Out(v("0.4.2")));
    u.start();
    wait(&u, |s| matches!(s, State::Downloading { done: 1.., .. }));
    u.cancel();
    assert_eq!(wait(&u, settled), State::Out(v("0.4.2")));
    assert_eq!(game.files("game"), ["Lords.AppImage"]);
}

/// Ablation: `by_hand` in the fault arm of `Updater::get`.
#[test]
fn a_folder_the_game_may_not_change_sends_the_file_to_downloads() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (mut game, server) = (Game::new("locked"), Server::new(GOOD, Answer::Whole));
    // Root may write anywhere, so a folder that is not there stands in for a locked one.
    game.place.target = game.dir.join("nowhere/Lords.AppImage");
    let (u, s) = click(&game, &server);
    let file = game.dir.join("downloads/Open-Lords2-v0.4.2-x86_64.AppImage");
    assert_eq!(s, State::InDownloads { version: v("0.4.2"), file: file.clone() });
    assert_eq!(fs::read_to_string(file).unwrap(), GOOD);
    assert!(u.take().is_none());
    assert_eq!(game.files("downloads").len(), 1);
}

/// Ablation: `is_candidate` in `Updater::look`; `latest` for all leaves a candidate's players
/// without the next one.
#[test]
fn a_candidate_reads_the_list_and_still_goes_to_the_finished_version() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (game, server) = (Game::new("candidate"), Server::new(GOOD, Answer::Whole));
    for (have, want) in [("0.4.1", "0.4.2"), ("0.4.2-rc.1", "0.4.2"), ("0.4.2-rc.9", "0.4.2")] {
        let u = game.look(&server, have);
        assert_eq!(wait(&u, |s| *s != State::Quiet), State::Out(v(want)), "from {have}");
    }
    let u = game.look(&server, "0.4.3-rc.0");
    assert_eq!(wait(&u, |s| *s != State::Quiet), State::Out(v("0.4.3-rc.1")));
}

/// Ablation: `version <= have` in `newest`.
#[test]
fn nothing_is_offered_without_a_newer_version_or_without_an_answer() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (game, server) = (Game::new("quiet"), Server::new(GOOD, Answer::Whole));
    let same = game.look(&server, "0.4.2");
    server.heard(1);
    let gone = Server::closed();
    let offline = game.look(&gone, "0.4.1");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!((same.state(), offline.state()), (State::Quiet, State::Quiet));
    same.start();
    assert_eq!(same.state(), State::Quiet);
}

/// Ablation: `mine` and `STARTED` in `sweep`, each in turn.
#[test]
fn leftovers_of_a_finished_update_go_and_a_running_one_stays() {
    let game = Game::new("sweep");
    let at = |n: &str| game.dir.join("game").join(format!(".open-lords2-update-{n}"));
    for n in ["1", "2"] {
        fs::create_dir(at(n)).unwrap();
        fs::write(at(n).join("old"), OLD).unwrap();
    }
    fs::write(at("1").join("started"), "").unwrap();
    sweep(&game.place, Some(&at("1")));
    assert!(at("1").exists(), "the version before this one still works there");
    sweep(&game.place, None);
    assert!(!at("1").exists());
    assert!(at("2").join("old").exists());
    assert_eq!(game.installed(), OLD);
}
