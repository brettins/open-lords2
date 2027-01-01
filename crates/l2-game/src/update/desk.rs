//! [D] ours, C420: between `l2-update`, which works on a thread, and the title page's box.

use super::{plate, Notice, Shown};
use l2_update::{Outcome, Place, Source, Staged, State, Updater, Version};
use std::ffi::OsString;
use std::path::PathBuf;

/// Empty in every build but release.yml's, which is never offered an update.
const HAVE: &str = env!("L2_UPDATE_VERSION");
/// `http://127.0.0.1:<port>`: a server on this machine in GitHub's place, for tests.
const SERVER_VAR: &str = "LORDS2_UPDATE_SERVER";
/// From this version to itself, after the system refused the swap: the next try goes to Downloads.
const BY_HAND_VAR: &str = "OPEN_LORDS2_UPDATE_BY_HAND";
/// Ticks the box says *Starting* before the window goes, so that it is seen.
const FAREWELL: u32 = 25;

/// How this process came to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arrival {
    Usual,
    /// The version before this one waits for the file to appear.
    Updated { mark: PathBuf },
    /// This version runs again: the named one did not start or, `by_hand`, could not be put in place.
    PutBack { failed: String, by_hand: bool },
}

impl Arrival {
    /// Takes what `l2-update` left in the environment, before any thread runs.
    pub fn read() -> Arrival {
        let take = |k: &str| {
            let v = std::env::var_os(k);
            std::env::remove_var(k);
            v
        };
        let by_hand = take(BY_HAND_VAR).is_some();
        let (mark, failed) = (take(l2_update::MARK_VAR), take(l2_update::FAILED_VAR));
        match (mark, failed) {
            (Some(m), _) => Arrival::Updated { mark: m.into() },
            (_, Some(v)) => Arrival::PutBack { failed: v.to_string_lossy().into_owned(), by_hand },
            _ => Arrival::Usual,
        }
    }
}

pub struct Desk {
    have: Option<Version>,
    look: bool,
    updater: Option<Updater>,
    mark: Option<PathBuf>,
    by_hand: bool,
    presented: bool,
    /// Said once, about this start.
    news: Option<Notice>,
    /// The player clicked and has not left the title page since: the restart needs no other click.
    stayed: bool,
    farewell: u32,
    restart: Option<Staged>,
}

impl Desk {
    pub fn new(arrival: Arrival, look: bool) -> Desk {
        let have = Version::parse(HAVE);
        let version = have.map_or_else(|| env!("CARGO_PKG_VERSION").to_string(), |v| v.to_string());
        let by_hand = matches!(arrival, Arrival::PutBack { by_hand: true, .. });
        let (mark, news) = match arrival {
            Arrival::Usual => (None, None),
            Arrival::Updated { mark } => (Some(mark), Some(Notice::Updated { version })),
            Arrival::PutBack { failed, by_hand } => (None, Some(Notice::PutBack { version: failed, have: version, started: !by_hand, retry: false })),
        };
        Desk { have, look, updater: None, mark, by_hand, presented: false, news, stayed: false, farewell: 0, restart: None }
    }

    /// The first picture is on the screen: the version before this one may go, and the look for
    /// a newer one starts.
    pub fn presented(&mut self) {
        if std::mem::replace(&mut self.presented, true) {
            return;
        }
        let mark = self.mark.take();
        if let Some(mark) = &mark {
            if let Err(e) = std::fs::write(mark, "") {
                eprintln!("update: {}: {e}", mark.display());
            }
        }
        let (Some(have), Some(place)) = (self.have, Place::here()) else { return };
        let old = place.clone();
        std::thread::spawn(move || l2_update::sweep(&old, mark.as_deref().and_then(|m| m.parent())));
        if self.look && !turned_off() {
            self.updater = Some(Updater::look(Source { by_hand: self.by_hand, ..source() }, place, have));
        }
    }

    /// `title`: the title page is up, nothing is over it and no network game or lobby is open.
    /// True when the game should close and [`Desk::take_restart`] holds the new version.
    pub fn tick(&mut self, shown: &mut Shown, title: bool) -> bool {
        let clicked = std::mem::take(&mut shown.clicked);
        if !title {
            self.stayed = false;
            self.farewell = 0;
            if matches!(self.news, Some(Notice::Updated { .. })) {
                self.news = None;
            }
            *shown = Shown::default();
            return false;
        }
        if clicked {
            self.click(shown.notice.as_ref());
        }
        let state = self.updater.as_ref().map_or(State::Quiet, |u| u.state());
        if let (State::Ready(v), true) = (&state, self.stayed) {
            shown.notice = Some(Notice::Starting { version: v.to_string() });
            self.farewell += 1;
            if self.farewell >= FAREWELL {
                self.restart = self.updater.as_ref().and_then(|u| u.take());
                return self.restart.is_some();
            }
            return false;
        }
        shown.notice = self.notice(state);
        shown.hover &= shown.notice.as_ref().is_some_and(|n| n.button().is_some());
        false
    }

    fn notice(&self, state: State) -> Option<Notice> {
        let have = || self.have.map_or_else(String::new, |v| v.to_string());
        let version = |v: Version| v.to_string();
        Some(match (state, &self.news) {
            (State::Quiet, news) => return news.clone(),
            // A release newer than the one that did not start is news of its own.
            (State::Out(v), Some(Notice::PutBack { version: failed, have, started, .. })) if v.to_string() == *failed => {
                Notice::PutBack { version: failed.clone(), have: have.clone(), started: *started, retry: true }
            }
            (State::Out(v), _) => Notice::Out { version: version(v) },
            (State::Downloading { version: v, done, total }, _) => {
                Notice::Downloading { version: version(v), done: plate::steps(done, total), total: plate::STEPS }
            }
            (State::Ready(v), _) => Notice::Ready { version: version(v) },
            (State::Stopped, _) => Notice::Stopped { have: have() },
            (State::InDownloads { version: v, .. }, _) => Notice::InDownloads { version: version(v) },
        })
    }

    fn click(&mut self, on: Option<&Notice>) {
        let Some(u) = &self.updater else { return };
        match on {
            Some(Notice::Out { .. } | Notice::Stopped { .. } | Notice::PutBack { .. }) => {
                self.news = None;
                self.stayed = true;
                u.start();
            }
            Some(Notice::Downloading { .. }) => {
                self.stayed = false;
                u.cancel();
            }
            Some(Notice::Ready { .. }) => self.stayed = true,
            Some(Notice::InDownloads { .. }) => {
                if let State::InDownloads { file, .. } = u.state() {
                    l2_update::show(&file);
                }
            }
            _ => {}
        }
    }

    /// The game is closing without a restart.
    pub fn close(&mut self) {
        if let Some(u) = self.updater.take() {
            u.close();
        }
    }

    pub fn take_restart(&mut self) -> Option<Staged> {
        self.restart.take()
    }
}

fn source() -> Source {
    std::env::var(SERVER_VAR).ok().and_then(|u| Source::local(&u)).unwrap_or_else(Source::github)
}

/// `updates=0` in network.ini beside the exe: the Windows setup's opt-out, like `relay=` (#62).
fn turned_off() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|e| std::fs::read_to_string(e.with_file_name(crate::net::relay::INI)).ok())
        .and_then(|t| crate::net::relay::ini_value(&t, "updates"))
        .is_some_and(|v| v == "0")
}

/// Swaps `staged` in and starts it; otherwise starts this version again, or says where it is.
pub fn install(staged: Staged) {
    let version = staged.version.to_string();
    let args = restart_args(std::env::args_os().skip(1));
    let place = staged.stage.place.clone();
    let program = place.program();
    let outcome = staged.install(&args);
    let mut again = l2_update::command(&program, &args);
    again.env(l2_update::FAILED_VAR, version);
    match outcome {
        Outcome::Handed => return,
        Outcome::PutBack => {}
        Outcome::Refused => {
            again.env(BY_HAND_VAR, "1");
        }
        Outcome::Stranded(old) => {
            return crate::os::error("open-lords2", &format!("The update failed. Your old version is\n{}\nMove it back to\n{}", old.display(), place.target.display()));
        }
    }
    if let Err(e) = again.spawn() {
        crate::os::error("open-lords2", &format!("The update failed, and {} could not be opened again: {e}", program.display()));
    }
}

/// The arguments this process had, less those of `launch::args` that open the lobby.
fn restart_args(args: impl Iterator<Item = OsString>) -> Vec<OsString> {
    let mut out = Vec::new();
    let mut args = args.peekable();
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--join" | "--players") => {
                args.next();
            }
            Some("--host") => {
                args.next_if(|p| p.to_str().is_some_and(|p| p.parse::<u16>().is_ok()));
            }
            _ => out.push(a),
        }
    }
    out
}

#[cfg(test)]
#[path = "desk_tests.rs"]
mod tests;
