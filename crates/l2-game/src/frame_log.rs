//! `[D]` ours, #223: frame timing behind `LORDS2_REMOTE` (C261). The remote's
//! `timing <name>` writes `<dir>/<name>.txt` and starts the counters again; the first one starts them.
//! #232: the same four spans feed `perf`, when `LORDS2_PERF` is set.

use std::fmt::Write as _;
use std::time::Instant;

use super::perf::{thread_cpu_ns, Perf};

#[derive(Default)]
struct Samples(Vec<u32>);

impl Samples {
    fn add(&mut self, from: Instant) {
        self.0.push(from.elapsed().as_micros().min(u32::MAX as u128) as u32);
    }

    fn line(&mut self, name: &str, unit: &str, out: &mut String) {
        self.0.sort_unstable();
        let v = &self.0;
        let at = |p: usize| v.get((v.len() * p / 100).min(v.len().saturating_sub(1))).copied().unwrap_or(0);
        let mean = v.iter().map(|&x| x as u64).sum::<u64>() / v.len().max(1) as u64;
        let _ = writeln!(out, "{name} n {} mean {mean} p50 {} p95 {} p99 {} max {} {unit}", v.len(), at(50), at(95), at(99), at(100));
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Span {
    Tick,
    Draw,
    Convert,
    Render,
}

pub(crate) const NAMES: [&str; 4] = ["tick", "draw", "convert", "render"];

pub(crate) struct FrameLog {
    on: bool,
    since: Instant,
    spans: [Samples; 4],
    present_gap: Samples,
    move_gap: Samples,
    /// A pointer move to the end of the present that shows it.
    lag: Samples,
    moves_per_present: Samples,
    last_present: Option<Instant>,
    last_move: Option<Instant>,
    undrawn: Option<(Instant, u32)>,
    pub(crate) perf: Option<Perf>,
}

impl FrameLog {
    pub(crate) fn new() -> FrameLog {
        FrameLog { perf: Perf::from_env(), ..FrameLog::blank() }
    }

    fn blank() -> FrameLog {
        FrameLog {
            on: false,
            since: Instant::now(),
            spans: Default::default(),
            present_gap: Samples::default(),
            move_gap: Samples::default(),
            lag: Samples::default(),
            moves_per_present: Samples::default(),
            last_present: None,
            last_move: None,
            undrawn: None,
            perf: None,
        }
    }

    /// The clock, and the thread's CPU time when `perf` wants it.
    pub(crate) fn start(&self) -> Option<(Instant, u64)> {
        let cpu = if self.perf.is_some() { thread_cpu_ns() } else { 0 };
        (self.on || self.perf.is_some()).then(|| (Instant::now(), cpu))
    }

    pub(crate) fn end(&mut self, span: Span, from: Option<(Instant, u64)>) {
        let Some(from) = from else { return };
        if self.on {
            self.spans[span as usize].add(from.0);
        }
        if let Some(perf) = self.perf.as_mut() {
            perf.end(span, from);
        }
    }

    pub(crate) fn moved(&mut self) {
        if !self.on {
            return;
        }
        let now = Instant::now();
        if let Some(t) = self.last_move.replace(now) {
            self.move_gap.add(t);
        }
        let (_, n) = self.undrawn.get_or_insert((now, 0));
        *n += 1;
    }

    pub(crate) fn presented(&mut self) {
        if !self.on {
            return;
        }
        if let Some(t) = self.last_present.replace(Instant::now()) {
            self.present_gap.add(t);
        }
        if let Some((t, n)) = self.undrawn.take() {
            self.lag.add(t);
            self.moves_per_present.0.push(n);
        }
    }

    pub(crate) fn report(&mut self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "seconds {:.3}", self.since.elapsed().as_secs_f64());
        for (i, name) in NAMES.into_iter().enumerate() {
            self.spans[i].line(name, "us", &mut out);
        }
        self.present_gap.line("present_gap", "us", &mut out);
        self.move_gap.line("move_gap", "us", &mut out);
        self.lag.line("move_to_present", "us", &mut out);
        self.moves_per_present.line("moves_per_present", "moves", &mut out);
        *self = FrameLog { on: true, perf: self.perf.take(), ..FrameLog::blank() };
        out
    }
}
