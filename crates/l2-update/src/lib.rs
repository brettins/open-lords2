//! [D] ours, C420: the original has no updater. Finds a newer release on GitHub, downloads and
//! checks it, and swaps it in. A thread does the network; the game reads [`Updater::state`]
//! between frames.

mod feed;
mod fetch;
mod folders;
#[cfg(windows)]
mod installed;
mod place;
mod stage;
mod swap;
mod version;
#[cfg(windows)]
pub use installed::wide;

pub use fetch::get_bounded;
pub use folders::show;
pub use place::{Kind, Place};
pub use stage::{sweep, Staged};
pub use swap::{command, Outcome, FAILED_VAR, MARK_VAR};
pub use version::Version;

use feed::Offer;
use fetch::Fault;
use stage::Stage;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct Source {
    /// The repository in GitHub's API.
    pub api: String,
    /// Every download's address starts with it.
    pub downloads: String,
    /// Where a file goes that the player must open by hand.
    pub folder: Option<PathBuf>,
    /// Go there at once: the system refused the swap before.
    pub by_hand: bool,
}

impl Source {
    pub fn github() -> Source {
        Source {
            api: "https://api.github.com/repos/brettins/open-lords2".into(),
            downloads: "https://github.com/brettins/open-lords2/releases/download/".into(),
            folder: folders::downloads(),
            by_hand: false,
        }
    }

    /// A server on this machine, for tests; any other address is refused.
    pub fn local(url: &str) -> Option<Source> {
        let port = url.strip_prefix("http://127.0.0.1:")?;
        port.parse::<u16>().ok()?;
        Some(Source { api: format!("{url}/repo"), downloads: format!("{url}/files/"), folder: folders::downloads(), by_hand: false })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Not looked yet, no newer version, or GitHub did not answer: nothing to say.
    Quiet,
    Out(Version),
    Downloading { version: Version, done: u64, total: u64 },
    Ready(Version),
    Stopped,
    InDownloads { version: Version, file: PathBuf },
}

struct Shared {
    state: State,
    offer: Option<Offer>,
    staged: Option<Staged>,
}

#[derive(Clone)]
pub struct Updater {
    shared: Arc<Mutex<Shared>>,
    cancel: Arc<AtomicBool>,
    source: Source,
    place: Place,
}

impl Updater {
    /// Looks once, on a thread. The request carries no more than any visit to the page: the
    /// address asked for and the name `open-lords2`.
    pub fn look(source: Source, place: Place, have: Version) -> Updater {
        let u = Updater {
            shared: Arc::new(Mutex::new(Shared { state: State::Quiet, offer: None, staged: None })),
            cancel: Arc::default(),
            source,
            place,
        };
        let me = u.clone();
        thread::spawn(move || {
            let list = if have.is_candidate() { "releases?per_page=30" } else { "releases/latest" };
            match fetch::text(&me.agent(), &format!("{}/{list}", me.source.api)) {
                Ok(json) => {
                    if let Some(o) = feed::newest(&json, have, me.place.kind, &me.source.downloads) {
                        let mut s = me.lock();
                        s.state = State::Out(o.version);
                        s.offer = Some(o);
                    }
                }
                Err(e) => eprintln!("update: looking for a new version: {e}"),
            }
        });
        u
    }

    pub fn state(&self) -> State {
        self.lock().state.clone()
    }

    /// Downloads and unpacks on a thread. A second call while one runs does nothing.
    pub fn start(&self) {
        let offer = {
            let mut s = self.lock();
            let Some(o) = s.offer.clone() else { return };
            if matches!(s.state, State::Downloading { .. } | State::Ready(_)) {
                return;
            }
            s.state = State::Downloading { version: o.version, done: 0, total: o.swap.size };
            o
        };
        self.cancel.store(false, Relaxed);
        let me = self.clone();
        thread::spawn(move || {
            let (state, staged) = me.get(&offer);
            let mut s = me.lock();
            s.state = state;
            s.staged = staged;
        });
    }

    /// The box goes back to offering once the thread has stopped.
    pub fn cancel(&self) {
        self.cancel.store(true, Relaxed);
    }

    /// The checked new version, once.
    pub fn take(&self) -> Option<Staged> {
        self.lock().staged.take()
    }

    /// The game is closing: stops a download and leaves nothing of it.
    pub fn close(&self) {
        self.cancel();
        if let Some(staged) = self.take() {
            return staged.stage.discard();
        }
        for _ in 0..50 {
            if !matches!(self.state(), State::Downloading { .. }) {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let dir = Stage::folder(&self.place);
        if dir.exists() {
            stage::remove(&self.place, &dir);
        }
        // A read that is still stalled holds this one, and `sweep` never looks in Downloads.
        if let (State::Downloading { .. }, Some(dir), Some(o)) = (self.state(), &self.source.folder, &self.lock().offer) {
            let _ = std::fs::remove_file(part(dir, o));
        }
    }

    fn get(&self, offer: &Offer) -> (State, Option<Staged>) {
        let version = offer.version;
        if self.source.by_hand {
            return (self.by_hand(offer), None);
        }
        let stage = match Stage::new(self.place.clone()) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("update: {}: {e}", self.place.folder().display());
                return (self.by_hand(offer), None);
            }
        };
        if let Err(fault) = self.fetch(&offer.swap, &stage.download(), version) {
            stage.discard();
            return (stopped(fault, version), None);
        }
        match stage.unpack(version) {
            Ok(staged) => (State::Ready(version), Some(staged)),
            Err(e) => (stopped(Fault::Failed(e), version), None),
        }
    }

    fn by_hand(&self, offer: &Offer) -> State {
        let Some(dir) = &self.source.folder else { return State::Stopped };
        let (part, file) = (part(dir, offer), dir.join(&offer.by_hand.name));
        let version = offer.version;
        if let Err(fault) = self.fetch(&offer.by_hand, &part, version) {
            return stopped(fault, version);
        }
        match std::fs::rename(&part, &file) {
            Ok(()) => State::InDownloads { version, file },
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                stopped(Fault::Failed(e.to_string()), version)
            }
        }
    }

    fn fetch(&self, asset: &feed::Asset, to: &Path, version: Version) -> Result<(), Fault> {
        fetch::file(&self.agent(), asset, to, &mut |done| {
            self.lock().state = State::Downloading { version, done, total: asset.size };
            !self.cancel.load(Relaxed)
        })
    }

    fn agent(&self) -> ureq::Agent {
        fetch::agent(self.source.api.starts_with("http://"))
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn part(downloads: &Path, offer: &Offer) -> PathBuf {
    downloads.join(format!("{}.part", offer.by_hand.name))
}

fn stopped(fault: Fault, version: Version) -> State {
    if let Fault::Cancelled = fault {
        return State::Out(version);
    }
    eprintln!("update: {fault}");
    State::Stopped
}
