//! Finishing before a restart, and what an operator may ask (#14, C409).

use std::net::{SocketAddr, TcpStream};
use std::time::Instant;

use crate::protocol::{write_line, Answer, Request};
use crate::server::{log, Config, Shared, State};

/// `NO` to a new game while the relay finishes (C409).
pub const RESTARTING: &str = "restarting soon";

/// The relay's switch, for the process that runs it (C409).
#[derive(Clone)]
pub struct Handle {
    pub(crate) state: Shared,
    pub(crate) config: Config,
}

impl Handle {
    /// No new codes; the codes given out and the pairs go on (C409).
    pub fn finish(&self) {
        set(&self.state, &self.config, true);
    }

    pub fn finished(&self) -> bool {
        self.state.lock().map(|s| s.finished(&self.config, Instant::now())).unwrap_or(true)
    }

    pub fn live_codes(&self) -> usize {
        self.state.lock().map(|s| s.live_codes()).unwrap_or(0)
    }
}

fn set(shared: &Shared, config: &Config, finishing: bool) {
    let changed = shared.lock().is_ok_and(|mut s| s.set_finishing(finishing, Instant::now()));
    if changed {
        log(config, if finishing { "finishing: no new codes" } else { "taking new games" });
    }
}

/// [D] C409: only a program on the relay's own machine is its operator. With a
/// proxy in front that is a loopback peer whose first line is not a PROXY line.
pub(crate) fn is_operator(peer: SocketAddr) -> bool {
    peer.ip().to_canonical().is_loopback()
}

/// Totals for anyone; the codes themselves, and `FINISH` and `RESUME`, for the
/// operator only: a code is all a stranger needs to join a game (C409).
pub(crate) fn answer(
    stream: &mut TcpStream,
    request: &Request,
    operator: bool,
    connections: usize,
    shared: &Shared,
    config: &Config,
) {
    match request {
        Request::Finish if operator => set(shared, config, true),
        Request::Resume if operator => set(shared, config, false),
        Request::Status => {}
        _ => return,
    }
    let Ok(lines) = shared.lock().map(|s| report(&s, operator, connections, config)) else { return };
    for line in lines {
        if write_line(stream, &line.line()).is_err() {
            return;
        }
    }
}

fn report(state: &State, operator: bool, connections: usize, config: &Config) -> Vec<Answer> {
    let now = Instant::now();
    let mut lines = vec![Answer::Status {
        codes: state.live_codes(),
        pairs: state.pairs(),
        connections,
        word: state.word(config, now),
    }];
    if operator {
        lines.extend(state.games(now));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red on ablation of `is_loopback`, or of `to_canonical` (`[::]` listens dual-stack).
    #[test]
    fn only_the_machine_itself_is_the_operator() {
        let from = |ip: &str| is_operator(SocketAddr::new(ip.parse().unwrap(), 50000));
        assert!(["127.0.0.1", "::1", "::ffff:127.0.0.1"].into_iter().all(from));
        assert!(!["192.0.2.7", "172.16.0.2", "2001:db8::7", "::ffff:192.0.2.7"].into_iter().any(from));
    }
}
