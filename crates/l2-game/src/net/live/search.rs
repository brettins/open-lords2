//! `[D]` C403: a seat with no host asks for its place again, by each way it was given in turn,
//! until one answers with the world. Connects run on a thread (D-5).

use super::super::{driver, relay};
use super::{PeerId, QUIET, TIMEOUT};
use l2_net::{decode_all, Canonical, Join, Message, NoSeat, Rejoin, TcpTransport, Transport, Way};
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// Pumps before the next way is tried: half a second. `[I]` ours.
const PAUSE: u32 = QUIET / 10;

enum Step {
    Rest(u32),
    /// `Err(false)`: the join-code service or this computer's own network is down, which says nothing of the host.
    Dial(Receiver<Result<TcpTransport, bool>>),
    /// Pumps left for an answer, and whether the host has said [`Message::Held`].
    Ask(TcpTransport, u32, bool),
}

pub(super) enum News {
    Nothing,
    /// By code, if the last is true.
    Seated(TcpTransport, Box<Rejoin>, bool),
    /// The computer has this seat's realm.
    Gone(NoSeat),
}

pub(super) struct Search {
    ways: Vec<Way>,
    next: usize,
    step: Step,
    pub pumps: u32,
    /// Pumps this search may last: twice as long once a host has answered, which may take [`TIMEOUT`]
    /// to miss a seat whose connection broke at this end alone.
    pub budget: u32,
    /// This round reached something that would know the host.
    answered: bool,
    /// Times every way has been tried since a host last answered.
    pub rounds: u32,
}

impl Search {
    pub fn new(ways: Vec<Way>) -> Search {
        Search { ways, next: 0, step: Step::Rest(0), pumps: 0, budget: TIMEOUT, answered: false, rounds: 0 }
    }

    /// A host has this player, and says so every `BEAT`.
    pub fn is_held(&self) -> bool {
        matches!(self.step, Step::Ask(.., true))
    }

    fn give_up(&mut self, answered: bool) {
        self.next += 1;
        self.answered |= answered;
        if self.next >= self.ways.len() {
            self.next = 0;
            self.rounds += u32::from(std::mem::take(&mut self.answered));
        }
        self.step = Step::Rest(PAUSE);
    }

    pub fn pump(&mut self, join: impl FnOnce() -> Join) -> News {
        self.pumps += 1;
        match &mut self.step {
            Step::Rest(0) => self.step = Step::Dial(dial(self.ways[self.next].clone())),
            Step::Rest(n) => *n -= 1,
            Step::Dial(rx) => match rx.try_recv() {
                Err(TryRecvError::Empty) => {}
                Ok(Ok(mut t)) => {
                    let _ = t.send(driver::HOST, &Canonical::bytes_of(&Message::Join(join())));
                    self.step = Step::Ask(t, QUIET, false);
                }
                Ok(Err(answered)) => self.give_up(answered),
                Err(TryRecvError::Disconnected) => self.give_up(false),
            },
            Step::Ask(..) => return self.listen(),
        }
        News::Nothing
    }

    /// One message a pass: the packets behind a `Rejoin` are the new session's.
    fn listen(&mut self) -> News {
        let Step::Ask(t, left, held) = &mut self.step else { return News::Nothing };
        if let Some((_, bytes)) = t.poll() {
            match decode_all::<Message>(&bytes) {
                Ok(Message::Rejoin(r)) => {
                    let t = std::mem::replace(t, TcpTransport::empty());
                    return News::Seated(t, r, matches!(self.ways[self.next], Way::Code { .. }));
                }
                // The search starts afresh if this host is lost too.
                Ok(Message::Held) => {
                    (*left, *held) = (TIMEOUT, true);
                    (self.pumps, self.rounds, self.answered) = (0, 0, false);
                }
                Ok(Message::NoSeat(why @ NoSeat::Retired)) => return News::Gone(why),
                // The host still plays and has not missed this seat yet.
                Ok(Message::NoSeat(_)) => {
                    self.give_up(true);
                    self.rounds = 0;
                    self.budget = 2 * TIMEOUT;
                }
                _ => {}
            }
            return News::Nothing;
        }
        *left = left.saturating_sub(1);
        if *left == 0 || t.peers().is_empty() {
            self.give_up(true);
        }
        News::Nothing
    }
}

fn dial(way: Way) -> Receiver<Result<TcpTransport, bool>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(match way {
            Way::Address(at) => driver::dial_address(&at).map_err(|(_, asked)| asked),
            Way::Code { relay, code } => relay::ask_in(&relay, &code)
                .map_err(|f| !matches!(f, relay::Fault::Unreachable(_)))
                .and_then(|s| TcpTransport::adopt(s, PeerId(0)).map_err(|_| true)),
        });
    });
    rx
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
