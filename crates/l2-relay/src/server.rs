//! The relay's listener and its table of live codes (C254). One thread per
//! connection; the table behind one mutex.

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::limits::{Gate, Pass, CODES_PER_IP, CONNECTIONS, CONNECTIONS_PER_IP, SMALLEST_GAME};
use crate::finish::{Handle, RESTARTING};
use crate::protocol::{Answer, Word, CODE_LEN, KEY_LEN, MAX_WAITING, TOKEN_LEN};
use crate::rand;

/// The timings of C254: ping idle hosts every 20 s, drop one silent for 90 s,
/// give a host 10 s to ACCEPT, and a new connection 10 s to say its line. The
/// limits are #14's.
#[derive(Debug, Clone)]
pub struct Config {
    pub ping: Duration,
    pub silence: Duration,
    pub answer: Duration,
    pub handshake: Duration,
    pub connections: usize,
    pub connections_per_ip: usize,
    pub codes_per_ip: usize,
    pub refill: Duration,
    /// A pair silent both ways this long is closed: with both ends gone and no
    /// FIN it would hold its address's places for good. The game sends no ping, so
    /// a lobby nobody touches for as long goes too (#14).
    pub idle: Duration,
    /// While finishing with no pair, the relay waits this long after the last
    /// [`State::stir`], so that a dropped player can come back or host again (C409).
    /// A joined game's code waits as long for a `TAKE` after its host is gone (C403).
    pub rejoin: Duration,
    /// A proxy in front names the client in a PROXY v1 line (#14).
    pub proxied: bool,
    pub log: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            ping: Duration::from_secs(20),
            silence: Duration::from_secs(90),
            answer: Duration::from_secs(10),
            handshake: Duration::from_secs(10),
            connections: CONNECTIONS,
            connections_per_ip: CONNECTIONS_PER_IP,
            codes_per_ip: CODES_PER_IP,
            refill: Duration::from_secs(1),
            idle: Duration::from_secs(3600),
            rejoin: Duration::from_secs(120),
            proxied: false,
            log: true,
        }
    }
}

impl Config {
    /// As many as could each be joined once, so lone hosts leave room for joiners (#14).
    pub fn codes(&self) -> usize {
        self.connections / SMALLEST_GAME
    }
}

const RETRY: Duration = Duration::from_millis(100);

pub(crate) type Shared = Arc<Mutex<State>>;

/// A host's control connection. `end` is apart from the writer's lock, which a host that never
/// reads holds for `config.handshake`: closing it must not wait, [`State`] being locked (C403).
pub(crate) struct Line {
    pub write: Mutex<TcpStream>,
    end: TcpStream,
}

impl Line {
    pub fn new(stream: &TcpStream) -> io::Result<Control> {
        Ok(Arc::new(Line { write: Mutex::new(stream.try_clone()?), end: stream.try_clone()? }))
    }

    pub fn say(&self, line: &str) -> bool {
        self.write.lock().is_ok_and(|mut w| crate::protocol::write_line(&mut *w, line).is_ok())
    }
}

pub(crate) type Control = Arc<Line>;

pub(crate) struct HostEntry {
    pub ctl: Control,
    /// Who shows it may take the code over (C403).
    key: String,
    /// When the control connection closed: nobody hosts the code (C403).
    orphaned: Option<Instant>,
    /// Someone joined by this code: only a game is worth taking over (C403).
    joined: bool,
    pub waiting: usize,
    pub source: IpAddr,
    pairs: usize,
    since: Instant,
}

/// The ACCEPT stream, holding its place while it is piped (#14).
pub(crate) type HostSide = (TcpStream, Pass);

pub(crate) struct Pending {
    pub code: String,
    pub hand: Sender<HostSide>,
}

#[derive(Default)]
pub(crate) struct State {
    codes: HashMap<String, HostEntry>,
    tokens: HashMap<String, Pending>,
    pairs: usize,
    /// Pairs an address is in, and when that last changed (C409).
    players: HashMap<IpAddr, (usize, Instant)>,
    /// `Some` while finishing: the later of the switch and the last `stir` (C409).
    finishing: Option<Instant>,
}

impl State {
    pub fn set_finishing(&mut self, on: bool, now: Instant) -> bool {
        let changed = self.finishing.is_some() != on;
        if changed {
            self.finishing = on.then_some(now);
        }
        changed
    }

    fn stir(&mut self) {
        if let Some(quiet) = &mut self.finishing {
            *quiet = Instant::now();
        }
    }

    /// C409: no pair, and either no `stir` for `config.rejoin`, or no code and no player within it.
    pub fn finished(&self, config: &Config, now: Instant) -> bool {
        self.finishing.is_some_and(|quiet| {
            let recent = |at| now.saturating_duration_since(at) < config.rejoin;
            let nobody = self.live_codes() == 0 && !self.players.values().any(|(_, at)| recent(*at));
            self.pairs == 0 && (nobody || !recent(quiet))
        })
    }

    pub fn word(&self, config: &Config, now: Instant) -> Word {
        match self.finishing {
            None => Word::Open,
            Some(_) if self.finished(config, now) => Word::Done,
            Some(_) => Word::Finishing,
        }
    }

    pub fn pairs(&self) -> usize {
        self.pairs
    }

    pub fn games(&self, now: Instant) -> Vec<Answer> {
        let mut hosts: Vec<_> = self.codes.iter().filter(|(_, h)| h.orphaned.is_none()).collect();
        hosts.sort_by_key(|(_, h)| h.since);
        let minutes = |h: &HostEntry| now.saturating_duration_since(h.since).as_secs() / 60;
        hosts.iter().map(|(c, h)| Answer::Game { code: c.to_string(), pairs: h.pairs, minutes: minutes(h) }).collect()
    }

    /// In a pair now or within `config.rejoin`: when a host is lost its pairs end
    /// before the player who takes over can ask for a code (C409).
    fn playing(&self, source: IpAddr, config: &Config) -> bool {
        self.players.get(&source).is_some_and(|(n, at)| *n > 0 || at.elapsed() < config.rejoin)
    }

    fn count_pair(&mut self, pair: &Joined, joined: bool) {
        let now = Instant::now();
        let step = |n: &mut usize| *n = if joined { *n + 1 } else { n.saturating_sub(1) };
        step(&mut self.pairs);
        self.players.retain(|_, (n, at)| *n > 0 || now.saturating_duration_since(*at) < pair.rejoin);
        for source in pair.sources {
            let player = self.players.entry(source).or_insert((0, now));
            step(&mut player.0);
            player.1 = now;
        }
        if let Some(host) = self.codes.get_mut(&pair.code) {
            step(&mut host.pairs);
            host.joined |= joined;
        }
        self.stir();
    }

    /// Unique among the live codes (C254); at most `config.codes()` in all and
    /// `config.codes_per_ip` for one address (#14).
    pub fn issue_code(
        &mut self,
        ctl: Control,
        source: IpAddr,
        config: &Config,
    ) -> Result<(String, String), &'static str> {
        if self.finishing.is_some() && !self.playing(source, config) {
            return Err(RESTARTING);
        }
        self.codes.retain(|_, h| h.orphaned.is_none_or(|at| at.elapsed() < config.rejoin));
        if self.hosted().filter(|h| h.source == source).count() >= config.codes_per_ip {
            return Err("too many games from your address");
        }
        if self.live_codes() >= config.codes() {
            return Err("too many games");
        }
        let code = loop {
            let c = rand::symbols(CODE_LEN);
            if !self.codes.contains_key(&c) {
                break c;
            }
        };
        let (key, since) = (rand::symbols(KEY_LEN), Instant::now());
        let host = HostEntry { ctl, key: key.clone(), orphaned: None, joined: false, waiting: 0, source, pairs: 0, since };
        self.codes.insert(code.clone(), host);
        self.stir();
        Ok((code, key))
    }

    /// C403: the code goes to `ctl`, with a new key, so the host before cannot take it back. A host
    /// still connected loses it: the relay hears of a dead one only after `config.silence`.
    /// Past the code limits too, or a full service would end games that are being played; each still
    /// needs a connection.
    pub fn take_code(&mut self, code: &str, key: &str, ctl: Control, source: IpAddr) -> Result<(String, String), &'static str> {
        let host = self.codes.get_mut(code).filter(|h| h.key == key).ok_or("unknown code")?;
        let _ = std::mem::replace(&mut host.ctl, ctl).end.shutdown(std::net::Shutdown::Both);
        host.key = rand::symbols(KEY_LEN);
        (host.source, host.orphaned, host.waiting) = (source, None, 0);
        let key = host.key.clone();
        self.tokens.retain(|_, p| p.code != code);
        self.stir();
        Ok((code.to_string(), key))
    }

    /// C403: only the host at `ctl` changes its key.
    pub fn new_key(&mut self, code: &str, ctl: &Control) -> Option<String> {
        let host = self.codes.get_mut(code).filter(|h| Arc::ptr_eq(&h.ctl, ctl))?;
        host.key = rand::symbols(KEY_LEN);
        Some(host.key.clone())
    }

    /// C254: the code ends with its control connection; a joined game's waits for a `TAKE` (C403).
    pub fn retire_code(&mut self, code: &str, ctl: &Control) {
        let Some(host) = self.codes.get_mut(code).filter(|h| Arc::ptr_eq(&h.ctl, ctl)) else { return };
        host.orphaned = Some(Instant::now());
        if !host.joined {
            self.codes.remove(code);
        }
        self.tokens.retain(|_, p| p.code != code);
    }

    /// At most [`MAX_WAITING`] joiners per code (C254: 4, the game seats 5).
    pub fn enlist(&mut self, code: &str) -> Result<Enlisted, &'static str> {
        let host = self.codes.get_mut(code).ok_or("unknown code")?;
        if host.orphaned.is_some() {
            return Err("host left");
        }
        if host.waiting >= MAX_WAITING {
            return Err("too many waiting");
        }
        host.waiting += 1;
        let (ctl, source) = (host.ctl.clone(), host.source);
        let token = loop {
            let t = rand::symbols(TOKEN_LEN);
            if !self.tokens.contains_key(&t) {
                break t;
            }
        };
        self.stir();
        let (hand, wait) = mpsc::channel();
        self.tokens.insert(token.clone(), Pending { code: code.to_string(), hand });
        Ok(Enlisted { token, ctl, source, wait })
    }

    pub fn claim(&mut self, token: &str) -> Option<Sender<HostSide>> {
        let pending = self.tokens.remove(token)?;
        if let Some(host) = self.codes.get_mut(&pending.code) {
            host.waiting = host.waiting.saturating_sub(1);
        }
        Some(pending.hand)
    }

    fn hosted(&self) -> impl Iterator<Item = &HostEntry> {
        self.codes.values().filter(|h| h.orphaned.is_none())
    }

    pub fn live_codes(&self) -> usize {
        self.hosted().count()
    }
}

pub(crate) struct Enlisted {
    pub token: String,
    pub ctl: Control,
    /// The host's.
    pub source: IpAddr,
    pub wait: Receiver<HostSide>,
}

/// One pair, counted while it lasts (C409).
pub(crate) struct Joined {
    shared: Shared,
    code: String,
    sources: [IpAddr; 2],
    rejoin: Duration,
}

impl Joined {
    pub fn count(shared: &Shared, code: &str, sources: [IpAddr; 2], config: &Config) -> Joined {
        let pair = Joined { shared: shared.clone(), code: code.to_string(), sources, rejoin: config.rejoin };
        if let Ok(mut s) = shared.lock() {
            s.count_pair(&pair, true);
        }
        pair
    }
}

impl Drop for Joined {
    fn drop(&mut self) {
        if let Ok(mut s) = self.shared.lock() {
            s.count_pair(self, false);
        }
    }
}

pub struct Relay {
    listener: TcpListener,
    config: Config,
    state: Shared,
}

impl Relay {
    pub fn bind(addr: impl ToSocketAddrs) -> io::Result<Relay> {
        let listener = TcpListener::bind(addr)?;
        Ok(Relay { listener, config: Config::default(), state: Shared::default() })
    }

    pub fn with_config(mut self, config: Config) -> Relay {
        self.config = config;
        self
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// Take it after [`Relay::with_config`]: it keeps the timings (C409).
    pub fn handle(&self) -> Handle {
        Handle { state: self.state.clone(), config: self.config.clone() }
    }

    pub fn serve(self) -> io::Result<()> {
        if self.config.log {
            println!(
                "listening on {}, {} connections, {} codes{}",
                self.listener.local_addr()?,
                self.config.connections,
                self.config.codes(),
                if self.config.proxied { ", behind a proxy" } else { "" },
            );
        }
        let gate = Arc::new(Gate::default());
        loop {
            let (stream, peer) = match self.listener.accept() {
                Ok(accepted) => accepted,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::ConnectionAborted | io::ErrorKind::ConnectionReset
                    ) =>
                {
                    continue
                }
                // `accept(2)`: network errors are reported here too, and `EMFILE`
                // passes when a game ends. Returning would drop every game (#14).
                Err(e) => {
                    log(&self.config, &format!("accept: {e}"));
                    std::thread::sleep(RETRY);
                    continue;
                }
            };
            let Some(pass) = gate.enter(&self.config) else { continue };
            let (state, config) = (self.state.clone(), self.config.clone());
            // `thread::spawn` panics where `Builder` returns the refusal (#14).
            let spawned = std::thread::Builder::new()
                .spawn(move || crate::session::run(stream, peer, pass, state, config));
            if let Err(e) = spawned {
                log(&self.config, &format!("thread: {e}"));
            }
        }
    }

    pub fn spawn(self) -> JoinHandle<io::Result<()>> {
        std::thread::spawn(move || self.serve())
    }
}

pub(crate) fn log(config: &Config, event: &str) {
    if config.log {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        println!("{now} {event}");
    }
}
