//! #182: the output stream, lost and rebuilt. [V] from cpal 0.16.0's source, per back
//! end, what its error callback means:
//!
//! * ALSA (`src/host/alsa/mod.rs`): `output_stream_worker` calls it and polls again, so
//!   a dead device is a callback a pass without limit, and a live one can report too
//!   (`stream_timestamp`, `:861`). `process_output`'s `writei` loop (`:870`) never
//!   leaves on an error, so `Stream::drop`'s join (`:1018`) can wait for ever. Under
//!   PipeWire an underrun alone is a dead stream: `pcm_pipewire.c`'s
//!   `snd_pcm_pipewire_poll_revents` sets `POLLERR` in `SND_PCM_STATE_XRUN` and cpal
//!   never calls `prepare` for it. That is the Alt-Tab of the report.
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

    /// #182: `alsa/mod.rs:870`, the worker whose join may never return. Its stream is
    /// dropped on a thread of its own.
    pub fn reaps(self) -> bool {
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
        let Some(stream) = self.stream.take() else { return };
        if self.backend.reaps() {
            struct Reaped(Stream);
            // SAFETY: [V] cpal 0.16.0 `alsa/mod.rs:1010`: its `Stream` is a `JoinHandle`,
            // an `Arc<StreamInner>` (`unsafe impl Sync`, an `alsa::PCM`) and a pipe. Only
            // `platform/mod.rs:755`'s marker for the other back ends makes it `!Send`.
            unsafe impl Send for Reaped {}
            let reaped = Reaped(stream);
            let _ = std::thread::Builder::new().name("l2-sound-reap".into()).spawn(move || {
                let reaped = reaped;
                drop(reaped.0);
            });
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
    /// #182: at exit too, so the join at `alsa/mod.rs:1018` cannot hold it.
    fn drop(&mut self) {
        self.discard();
    }
}

#[cfg(test)]
mod tests;
