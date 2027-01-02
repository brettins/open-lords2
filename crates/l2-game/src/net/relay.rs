//! The game's end of the join-code relay (`docs/netcode.md` §7 *Join codes
//! and the relay*, C254). Every socket call here runs on a thread or without
//! blocking: the `Driver` is pumped between frames (D-5).

use l2_relay::client;
pub use l2_relay::client::Fault;
use l2_relay::protocol::{parse_answer, split_lines, write_line, Answer, Request};
use std::io::{ErrorKind, Read};
use std::net::TcpStream;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::OnceLock;
use std::time::Duration;

/// Empty until a relay is deployed; the lead sets it once (C254).
/// `open-lords2-relay` on fly.io (yyz), its dedicated IPv4: `tools/relay/README.md`.
pub const DEFAULT_RELAY: &str = "37.16.14.84:4714";
pub const RELAY_VAR: &str = "LORDS2_RELAY";
const CONNECT: Duration = Duration::from_secs(5);
/// Tries a new host makes for the code: without it nobody finds the game. `[I]` ours.
const TAKES: u32 = 5;
/// A joiner waits this long for the host's ACCEPT (C254: the relay's own limit is 10 s).
pub const JOIN_WAIT: Duration = Duration::from_secs(12);
pub const NOT_CONFIGURED: &str =
    "No join-code service is configured. Type the host's address instead.";

static FLAG: OnceLock<String> = OnceLock::new();

/// `--relay host:port` (C254).
pub fn configure(address: &str) {
    let _ = FLAG.set(address.trim().to_string());
}

thread_local! {
    static HERE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// For tests: this thread's service, "" for none. [`configure`] would set every other test's too.
#[doc(hidden)]
pub fn configure_here(address: &str) {
    HERE.set(Some(address.to_string()));
}

/// [D] C254, #62: `--relay`, `LORDS2_RELAY`, `relay=` in [`INI`] beside the exe,
/// [`DEFAULT_RELAY`]; the first present wins, empty is none.
pub fn configured() -> Option<String> {
    let ini = std::env::current_exe()
        .ok()
        .and_then(|e| std::fs::read_to_string(e.with_file_name(INI)).ok())
        .and_then(|t| ini_relay(&t));
    pick(HERE.with_borrow(Clone::clone).or_else(|| FLAG.get().cloned()), std::env::var(RELAY_VAR).ok(), ini)
}

/// [D] #62: the setup's join-code opt-out.
pub const INI: &str = "network.ini";

fn ini_relay(text: &str) -> Option<String> {
    ini_value(text, "relay")
}

pub fn ini_value(text: &str, key: &str) -> Option<String> {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == key)
        .map(|(_, v)| v.trim().to_string())
}

fn pick(flag: Option<String>, env: Option<String>, ini: Option<String>) -> Option<String> {
    let s = flag.or(env).or(ini).unwrap_or_else(|| DEFAULT_RELAY.to_string());
    Some(s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn ask_in(relay: &str, code: &str) -> Result<TcpStream, Fault> {
    client::join(relay, code, CONNECT, JOIN_WAIT)
}

/// The joiner's thread: `JOIN 1 <code>` and the wait for `OK` (C254).
pub fn join(relay: &str, code: &str) -> Result<TcpStream, String> {
    ask_in(relay, code).map_err(|fault| match fault {
        Fault::Refused(why) if why == "unknown code" => {
            format!("No game has the code {code}. Check it with the host.")
        }
        Fault::Refused(why) if why == "host did not answer" => format!(
            "The host of {code} did not answer in {} seconds. Ask them to try again.",
            JOIN_WAIT.as_secs()
        ),
        Fault::Refused(why) if why == "too many waiting" => {
            format!("Too many are joining {code} at once. Try again in a moment.")
        }
        Fault::Refused(why) if why == "host left" => {
            format!("The host of {code} left before you were in.")
        }
        Fault::Refused(why) => format!("The join-code service refused: {why}."),
        Fault::Unreachable(e) => format!(
            "The join-code service at {relay} did not answer ({e}). Type the host's address instead."
        ),
        Fault::Protocol(_) => format!("{relay} is not a join-code service."),
    })
}

fn host_words(relay: &str, fault: &Fault) -> String {
    const STILL: &str = "Others can still join by address.";
    match fault {
        Fault::Unreachable(_) => format!("The join-code service at {relay} did not answer. {STILL}"),
        Fault::Refused(why) => format!("The join-code service at {relay} refused: {why}. {STILL}"),
        Fault::Protocol(_) => format!("{relay} is not a join-code service. {STILL}"),
    }
}

/// A host's control connection (C254), opened on a thread, read without blocking.
pub struct Host {
    relay: String,
    opening: Option<Receiver<Result<(TcpStream, String), Fault>>>,
    control: Option<TcpStream>,
    buffer: Vec<u8>,
    code: Option<String>,
    /// C403: what lets the next host take the code over; a relay from before it gives none.
    key: Option<String>,
    /// A new key is asked for (C403).
    rekeying: bool,
    status: Option<String>,
    accepting: Vec<Receiver<Result<TcpStream, Fault>>>,
}

impl Host {
    pub fn open(relay: String) -> Host {
        Host::ask(relay, |at| client::host(at, CONNECT))
    }

    /// C403: a lost host's code, which goes on as this one's.
    pub fn take(p: l2_net::Pass) -> Host {
        Host::ask(p.relay, move |at| {
            let mut last = client::take(at, &p.code, &p.key, CONNECT);
            for _ in 1..TAKES {
                if !matches!(last, Err(Fault::Unreachable(_))) {
                    break;
                }
                std::thread::sleep(Duration::from_secs(1));
                last = client::take(at, &p.code, &p.key, CONNECT);
            }
            last
        })
    }

    /// `[D]` C403: whoever was given the key can no longer take the code over.
    pub fn change_key(&mut self) {
        let Some(control) = self.control.as_mut().filter(|_| self.key.is_some()) else { return };
        self.key = None;
        self.rekeying = write_line(control, &Request::NewKey.line()).is_ok();
    }

    pub fn is_rekeying(&self) -> bool {
        self.rekeying
    }

    fn ask(relay: String, how: impl FnOnce(&str) -> Result<(TcpStream, String), Fault> + Send + 'static) -> Host {
        let (tx, rx) = mpsc::channel();
        let at = relay.clone();
        std::thread::spawn(move || {
            let _ = tx.send(how(&at));
        });
        Host {
            relay,
            opening: Some(rx),
            control: None,
            buffer: Vec::new(),
            code: None,
            key: None,
            rekeying: false,
            status: None,
            accepting: Vec::new(),
        }
    }

    pub fn code(&self) -> Option<&str> {
        self.code.as_deref()
    }

    pub fn pass(&self) -> Option<l2_net::Pass> {
        Some(l2_net::Pass { relay: self.relay.clone(), code: self.code.clone()?, key: self.key.clone()? })
    }

    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    fn lost(&mut self, why: String) {
        self.control = None;
        self.code = None;
        (self.key, self.rekeying) = (None, false);
        self.status = Some(why);
    }

    /// One non-blocking pass (D-5): the streams the relay paired, for `add` (C254).
    pub fn pump(&mut self) -> Vec<TcpStream> {
        self.collect_opening();
        self.service_control();
        let mut paired = Vec::new();
        self.accepting.retain(|rx| match rx.try_recv() {
            Err(TryRecvError::Empty) => true,
            Ok(Ok(stream)) => {
                paired.push(stream);
                false
            }
            Ok(Err(_)) | Err(TryRecvError::Disconnected) => false,
        });
        paired
    }

    fn collect_opening(&mut self) {
        let Some(rx) = &self.opening else { return };
        let result = match rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err(Fault::Unreachable(ErrorKind::ConnectionAborted.into()))
            }
            Ok(r) => r,
        };
        self.opening = None;
        match result {
            Ok((stream, code)) => match stream.set_nonblocking(true) {
                Ok(()) => {
                    let _ = stream.set_read_timeout(None);
                    self.control = Some(stream);
                    self.code = Some(code);
                    self.status = None;
                }
                Err(e) => self.status = Some(host_words(&self.relay, &Fault::Unreachable(e))),
            },
            Err(fault) => self.status = Some(host_words(&self.relay, &fault)),
        }
    }

    fn service_control(&mut self) {
        let Some(control) = self.control.as_mut() else { return };
        let mut chunk = [0u8; 256];
        loop {
            match control.read(&mut chunk) {
                Ok(0) => return self.closed(),
                Ok(n) => self.buffer.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => return self.closed(),
            }
        }
        let Some(lines) = split_lines(&mut self.buffer) else { return self.closed() };
        for line in lines {
            match parse_answer(&line) {
                Some(Answer::Ping) => {
                    let Some(control) = self.control.as_mut() else { return };
                    if write_line(control, &Request::Pong.line()).is_err() {
                        return self.closed();
                    }
                }
                Some(Answer::Join(token)) => self.accept(token),
                Some(Answer::Key(key)) => (self.key, self.rekeying) = (Some(key), false),
                _ => {}
            }
        }
    }

    fn closed(&mut self) {
        let why = format!(
            "The join-code service at {} closed the connection. Others can still join by address.",
            self.relay
        );
        self.lost(why);
    }

    /// `ACCEPT 1 <token>` on a thread (C254); `pump` collects the `OK`.
    fn accept(&mut self, token: String) {
        let (tx, rx) = mpsc::channel();
        let relay = self.relay.clone();
        std::thread::spawn(move || {
            let _ = tx.send(client::accept(&relay, &token, CONNECT));
        });
        self.accepting.push(rx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn o(s: &str) -> Option<String> {
        Some(s.to_string())
    }

    #[test]
    fn the_first_source_present_wins_and_empty_means_none() {
        assert_eq!(pick(None, None, None).as_deref(), Some(DEFAULT_RELAY));
        assert_eq!(pick(o(""), o("env:1"), None), None, "--relay \"\" turns it off");
        assert_eq!(pick(None, o("env:1"), o("")).as_deref(), Some("env:1"));
        assert_eq!(pick(None, None, o("")), None, "the setup's opt-out");
        assert_eq!(pick(None, None, o(" ini:2 ")).as_deref(), Some("ini:2"));
    }

    #[test]
    fn the_ini_line_is_read_with_or_without_a_value() {
        assert_eq!(ini_relay("[net]\r\nrelay=\r\n").as_deref(), Some(""));
        assert_eq!(ini_relay("[net]\nrelay=h:1\n").as_deref(), Some("h:1"));
        assert_eq!(ini_relay("[net]\n"), None);
        assert_eq!(ini_relay("relay = \n").as_deref(), Some(""), "typed by hand");
    }
}
