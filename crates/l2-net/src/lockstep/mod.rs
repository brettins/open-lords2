
mod pace;
mod session;
pub use pace::*;
pub use session::*;


use crate::canonical::{Canonical, Digest};
use crate::command::{Command, PlayerSlot, Tick};
use crate::desync::HISTORY;
use crate::packet::HaltReason;

pub trait Simulation {
    fn step(&mut self, tick: Tick, commands: &[Command]);

    fn encode_state(&self, out: &mut Canonical);

    /// C475: whether the next tick waits for `slot`. Read from the hashed world alone, so every seat answers alike.
    fn awaits(&self, _slot: PlayerSlot) -> bool {
        true
    }
}

pub fn state_digest(sim: &impl Simulation) -> Digest {
    let mut encoder = Canonical::hashing();
    sim.encode_state(&mut encoder);
    encoder.finish()
}

pub fn state_hash(sim: &impl Simulation) -> u64 {
    state_digest(sim).hash
}

pub fn state_snapshot(sim: &impl Simulation) -> Digest {
    let mut encoder = Canonical::recording();
    sim.encode_state(&mut encoder);
    encoder.finish()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub input_delay: u32,

    pub exchange_every: u32,

    pub history: usize,

    pub record: bool,

    pub lead_slack: u32,

    /// C475: ticks a seat not waited for may be behind before it is waited for after all.
    pub watch_lag: u32,
}

/// `[D]` ours: ten seconds of 16 ms ticks.
pub const WATCH_LAG: u32 = 625;

impl Config {
    pub fn battle() -> Config {
        Config {
            input_delay: 2,
            exchange_every: 1,
            history: HISTORY,
            record: true,
            lead_slack: 64,
            watch_lag: WATCH_LAG,
        }
    }

    pub fn kingdom() -> Config {
        Config {
            input_delay: 0,
            exchange_every: 1,
            history: HISTORY,
            record: true,
            lead_slack: 8,
            watch_lag: WATCH_LAG,
        }
    }
}

impl Default for Config {
    fn default() -> Config {
        Config::battle()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Advance {
    Stepped { tick: Tick, hash: u64 },
    Waiting { tick: Tick, missing: Vec<PlayerSlot> },
    /// C256: held at the barrier until the host's state for `at` is in.
    Resyncing { at: Tick },
    Halted(HaltReason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    UnknownSlot(PlayerSlot),
    OwnSlot(PlayerSlot),
    Duplicate { slot: PlayerSlot, tick: Tick },
    ForgedCommand { packet_from: PlayerSlot, command_from: PlayerSlot },
    TooFarAhead { tick: Tick, horizon: Tick },
    AlreadySimulated { tick: Tick },
    /// [D] #172: more acks than `MAX_ACKS`, the most `seal` sends.
    TooManyAcks { slot: PlayerSlot, count: usize },
    /// [D] #172: two commands of one packet share a sequence number, which `advance` halts on.
    RepeatedSequence { slot: PlayerSlot },
    /// [D] #172: an ack is for a tick before the packet's own; this one is at or after it.
    AckAhead { slot: PlayerSlot, ack: Tick, packet: Tick },
}

impl core::fmt::Display for SessionError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            SessionError::UnknownSlot(slot) => write!(f, "{slot} is not in this session"),
            SessionError::OwnSlot(slot) => write!(f, "a packet claiming to be from us ({slot})"),
            SessionError::Duplicate { slot, tick } => {
                write!(f, "a second packet from {slot} for {tick}")
            }
            SessionError::ForgedCommand { packet_from, command_from } => write!(
                f,
                "a packet from {packet_from} carried a command from {command_from}"
            ),
            SessionError::TooFarAhead { tick, horizon } => {
                write!(f, "{tick} is beyond the horizon ({horizon})")
            }
            SessionError::AlreadySimulated { tick } => write!(f, "{tick} has already been run"),
            SessionError::RepeatedSequence { slot } => write!(f, "a packet from {slot} repeats a command's sequence number"),
            SessionError::TooManyAcks { slot, count } => write!(f, "{count} acks in one packet from {slot}"),
            SessionError::AckAhead { slot, ack, packet } => {
                write!(f, "{slot} acked {ack} in a packet for {packet}")
            }
        }
    }
}

impl std::error::Error for SessionError {}

