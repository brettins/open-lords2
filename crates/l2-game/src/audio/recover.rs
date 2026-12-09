//! #182: the output stream, lost and rebuilt. [V] from cpal 0.16.0's source, per back
//! end, what its error callback means:
//!
//! * ALSA (`src/host/alsa/mod.rs`): `output_stream_worker` calls it and polls again, so
//!   a dead device is a callback a pass without limit, and a live one can report too
//!   (`stream_timestamp`, `:861`). `process_output`'s `writei` loop (`:870`) never
//!   leaves on an error, so `Stream::drop`'s join (`:1018`) can wait for ever.
//! * WASAPI (`src/host/wasapi/stream.rs`): every site returns `ControlFlow::Break`; the
//!   worker has exited.
//! * CoreAudio (`src/host/coreaudio/macos/mod.rs`): `add_disconnect_listener` pauses and
//!   reports `DeviceNotAvailable` with the stream's lock held; the render callback's
//!   own report (`:597`) leaves the stream running.

use std::fmt::Display;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const RETRY: Duration = Duration::from_secs(1);
/// [I] #182: a dead ALSA stream reports once a pass of a loop that no longer waits; a
/// live one at most once a period. No count is read from cpal.
pub const BURST: u32 = 64;
pub const BURST_WINDOW: Duration = Duration::from_millis(100);

pub type Stream = Box<dyn std::any::Any>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Alsa,
    Wasapi,
    CoreAudio,
}

impl Backend {
    #[cfg(windows)]
    pub const HOST: Backend = Backend::Wasapi;
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    pub const HOST: Backend = Backend::CoreAudio;
    #[cfg(not(any(windows, target_os = "macos", target_os = "ios")))]
    pub const HOST: Backend = Backend::Alsa;

    /// #182: `alsa/mod.rs:870`, the worker that cannot be joined. Its callback parks
    /// and its stream is forgotten, not dropped.
    pub fn abandons(self) -> bool {
        self == Backend::Alsa
    }
}

#[derive(Default)]
struct Slot {
    why: Option<String>,
    dead: bool,
    burst: u32,
    burst_from: Option<Instant>,
}

#[derive(Clone, Default)]
pub struct Fault(Arc<Mutex<Slot>>);

impl Fault {
    /// #182. Answers whether the stream is dead; the table is this module's header.
    pub fn raise(&self, backend: Backend, device_gone: bool, why: &dyn Display, now: Instant) -> bool {
        let Ok(mut slot) = self.0.lock() else { return false };
        if slot.why.is_none() {
            slot.why = Some(why.to_string());
        }
        let dead = device_gone
            || match backend {
                Backend::Wasapi => true,
                Backend::CoreAudio => false,
                Backend::Alsa => {
                    match slot.burst_from {
                        Some(from) if now.saturating_duration_since(from) <= BURST_WINDOW => slot.burst += 1,
                        _ => (slot.burst_from, slot.burst) = (Some(now), 1),
                    }
                    slot.burst >= BURST
                }
            };
        slot.dead |= dead;
        slot.dead
    }

    fn is_dead(&self) -> bool {
        self.0.lock().is_ok_and(|slot| slot.dead)
    }

    fn take(&self) -> (Option<String>, bool) {
        match self.0.lock() {
            Ok(mut slot) => (slot.why.take(), slot.dead),
            Err(_) => (None, false),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Up,
    Down { retry_at: Instant },
    Proving { since: Instant },
}

pub struct Output {
    stream: Option<Stream>,
    fault: Fault,
    backend: Backend,
    state: State,
    last: Option<Instant>,
    noted: bool,
}

impl Output {
    pub fn none() -> Output {
        Output::new(None, Fault::default(), Backend::HOST)
    }

    pub fn live(stream: Stream, fault: Fault, backend: Backend) -> Output {
        Output::new(Some(stream), fault, backend)
    }

    fn new(stream: Option<Stream>, fault: Fault, backend: Backend) -> Output {
        Output { stream, fault, backend, state: State::Up, last: None, noted: false }
    }

    pub fn is_live(&self) -> bool {
        self.stream.is_some()
    }

    fn discard(&mut self) {
        let stream = self.stream.take();
        if self.backend.abandons() {
            std::mem::forget(stream);
        }
    }

    /// #182. Answers how long the output has been down since the last call, for the
    /// caller to run the mix on unheard. A stream that dies inside [`RETRY`] of its
    /// opening never ended the episode: no line, and the next attempt waits.
    pub fn tick(
        &mut self,
        now: Instant,
        open: &mut dyn FnMut(&Fault) -> Result<Stream, String>,
        log: &mut dyn FnMut(String),
    ) -> Duration {
        let gap = match (self.state, self.last) {
            (State::Down { .. }, Some(last)) => now.saturating_duration_since(last),
            _ => Duration::ZERO,
        };
        self.last = Some(now);

        if self.stream.is_some() {
            match self.fault.take() {
                (why, true) => {
                    self.discard();
                    self.state = match self.state {
                        State::Proving { .. } => State::Down { retry_at: now + RETRY },
                        _ => {
                            let why = why.unwrap_or_default();
                            log(format!("sound: output lost ({why}); retrying every second"));
                            State::Down { retry_at: now }
                        }
                    };
                }
                (Some(why), false) if !self.noted => {
                    self.noted = true;
                    log(format!("sound: stream error ({why}); still playing"));
                }
                _ => {}
            }
        }

        match self.state {
            State::Down { retry_at } if now >= retry_at => {
                let fault = Fault::default();
                match open(&fault) {
                    Ok(stream) => {
                        self.stream = Some(stream);
                        self.fault = fault;
                        self.state = State::Proving { since: now };
                    }
                    Err(_) => self.state = State::Down { retry_at: now + RETRY },
                }
            }
            State::Proving { since } if now.saturating_duration_since(since) >= RETRY => {
                log("sound: output restored".to_string());
                self.state = State::Up;
            }
            _ => {}
        }
        gap
    }
}

impl Drop for Output {
    /// #182: at exit a parked worker (`alsa/mod.rs:1018`) is not joined either.
    fn drop(&mut self) {
        if self.fault.is_dead() {
            self.discard();
        }
    }
}

#[cfg(test)]
mod tests;
