//! [D] ours, #232: `LORDS2_PERF=<file>` appends one line a second saying what the frame loop cost;
//! `perf_box` shows the same on the screen. With neither, `start` returns `None` and nothing here reads a clock.

use std::collections::HashMap;
use std::io::Write;
use std::time::Instant;

use super::frame_log::{Span, NAMES};

#[derive(Default, Clone, Copy)]
struct Sum {
    n: u32,
    wall: u64,
    cpu: u64,
    max: u64,
}

/// What the window is showing, for the line's first fields.
pub(crate) struct Shown {
    pub screen: String,
    pub window: (u32, u32),
    pub canvas: (usize, usize),
    pub buffer: (u32, u32),
    /// #237: the card looks the colours up, and `buffer` is one pixel.
    pub card: bool,
    pub ticks: u64,
    pub dropped: u64,
}

/// One second's spans.
#[derive(Default, Clone, Copy)]
pub(crate) struct Second {
    sums: [Sum; 4],
    /// The whole process; `None` where the system does not say.
    pub cpu_pct: Option<f64>,
}

impl Second {
    /// (mean, most) wall milliseconds of one `span`.
    pub(crate) fn cost(&self, span: Span) -> (f64, f64) {
        let s = &self.sums[span as usize];
        (s.wall as f64 / 1e6 / f64::from(s.n.max(1)), s.max as f64 / 1e6)
    }

    pub(crate) fn frames(&self) -> u32 {
        self.sums[Span::Draw as usize].n
    }
}

pub(crate) struct Perf {
    out: Option<std::fs::File>,
    pub(crate) on_screen: bool,
    pub(crate) last: Option<Second>,
    began: Instant,
    since: Instant,
    sums: [Sum; 4],
    loops: u32,
    late_max: u64,
    main_cpu: u64,
    threads: HashMap<u32, u64>,
    allocs: u64,
    first_tick: Option<(Instant, u64)>,
}

impl Perf {
    pub(crate) fn from_env() -> Option<Perf> {
        let out = std::env::var_os("LORDS2_PERF")
            .and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok())?;
        Some(Perf::new(Some(out)))
    }

    pub(crate) fn new(out: Option<std::fs::File>) -> Perf {
        let now = Instant::now();
        Perf {
            out,
            on_screen: false,
            last: None,
            began: now,
            since: now,
            sums: Default::default(),
            loops: 0,
            late_max: 0,
            main_cpu: thread_cpu_ns(),
            threads: threads().into_iter().map(|(tid, _, ns)| (tid, ns)).collect(),
            allocs: 0,
            first_tick: None,
        }
    }

    pub(crate) fn shown(self) -> Perf {
        Perf { on_screen: true, ..self }
    }

    /// Off the screen; gone when no file wants it either.
    pub(crate) fn hidden(self) -> Option<Perf> {
        self.out.is_some().then_some(Perf { on_screen: false, last: None, ..self })
    }

    /// `from`: `FrameLog::start`'s clock and `thread_cpu_ns` at the span's start.
    pub(crate) fn end(&mut self, span: Span, from: (Instant, u64)) {
        let wall = from.0.elapsed().as_nanos() as u64;
        let s = &mut self.sums[span as usize];
        s.n += 1;
        s.wall += wall;
        s.cpu += thread_cpu_ns().saturating_sub(from.1);
        s.max = s.max.max(wall);
    }

    /// One pass of `about_to_wait`, `late_ns` after the tick it was woken for.
    pub(crate) fn woke(&mut self, late_ns: u64) {
        self.loops += 1;
        self.late_max = self.late_max.max(late_ns);
    }

    pub(crate) fn second(&self, cpu_pct: Option<f64>) -> Second {
        Second { sums: self.sums, cpu_pct }
    }

    /// Closes the second when it is over; `true` when the screen's figures changed.
    pub(crate) fn report(&mut self, shown: impl FnOnce() -> Shown) -> bool {
        if self.since.elapsed().as_millis() < 1000 {
            return false;
        }
        let now = Instant::now();
        let wall = now.duration_since(self.since).as_nanos() as u64;
        let ms = |ns: u64| ns as f64 / 1e6;
        let s = shown();
        let (t0, k0) = *self.first_tick.get_or_insert((now, s.ticks));
        let game_ms = (s.ticks - k0) * l2_game::TICK_MS as u64;
        let mut line = format!(
            "t={:.1} screen={} win={}x{} canvas={}x{} buf={}x{} card={} loops={} late_max_ms={:.2} game_ms={} wall_ms={} dropped={}",
            now.duration_since(self.began).as_secs_f64(),
            s.screen,
            s.window.0,
            s.window.1,
            s.canvas.0,
            s.canvas.1,
            s.buffer.0,
            s.buffer.1,
            s.card as u8,
            self.loops,
            ms(self.late_max),
            game_ms,
            now.duration_since(t0).as_millis(),
            s.dropped,
        );
        for (name, sum) in NAMES.iter().zip(self.sums) {
            line += &format!(" {name}={}/{:.2}/{:.2}/{:.2}", sum.n, ms(sum.wall), ms(sum.cpu), ms(sum.max));
        }
        let main = thread_cpu_ns();
        line += &format!(" main_cpu_pct={:.1}", main.saturating_sub(self.main_cpu) as f64 * 100.0 / wall as f64);
        let mut total = 0;
        let mut busy = Vec::new();
        for (tid, name, ns) in threads() {
            let d = ns.saturating_sub(self.threads.insert(tid, ns).unwrap_or(ns));
            total += d;
            if d * 1000 >= wall {
                busy.push(format!("{name}:{:.1}", d as f64 * 100.0 / wall as f64));
            }
        }
        line += &format!(" proc_cpu_pct={:.1} threads={}", total as f64 * 100.0 / wall as f64, busy.join(","));
        let allocs = alloc_count();
        line += &format!(" allocs={}", allocs - self.allocs);
        if let Some(out) = self.out.as_mut() {
            let _ = writeln!(out, "{line}");
        }
        self.last = Some(self.second((total > 0).then_some(total as f64 * 100.0 / wall as f64)));
        self.allocs = allocs;
        self.main_cpu = main;
        self.since = now;
        self.sums = Default::default();
        self.loops = 0;
        self.late_max = 0;
        self.on_screen
    }
}

/// clock_gettime(2), `CLOCK_THREAD_CPUTIME_ID` = 3 in linux/time.h.
#[cfg(target_os = "linux")]
pub(crate) fn thread_cpu_ns() -> u64 {
    extern "C" {
        fn clock_gettime(clock: i32, ts: *mut [i64; 2]) -> i32;
    }
    let mut ts = [0i64; 2];
    // SAFETY: `timespec` on 64-bit Linux is two `i64`; the call writes only `ts`.
    if unsafe { clock_gettime(3, &mut ts) } != 0 {
        return 0;
    }
    ts[0] as u64 * 1_000_000_000 + ts[1] as u64
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn thread_cpu_ns() -> u64 {
    0
}

/// proc(5): `/proc/self/task/<tid>/schedstat`'s first field is nanoseconds on a CPU.
fn threads() -> Vec<(u32, String, u64)> {
    let Ok(dir) = std::fs::read_dir("/proc/self/task") else { return vec![] };
    dir.flatten()
        .filter_map(|e| {
            let tid = e.file_name().to_str()?.parse().ok()?;
            let stat = std::fs::read_to_string(e.path().join("schedstat")).ok()?;
            let ns = stat.split_whitespace().next()?.parse().ok()?;
            let name = std::fs::read_to_string(e.path().join("comm")).unwrap_or_default();
            Some((tid, name.trim().to_string(), ns))
        })
        .collect()
}

/// [D] ours: allocations so far, for `perf`; 0 without the `count-allocs` feature.
#[cfg(feature = "count-allocs")]
mod counting {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicU64, Ordering};
    pub(crate) static COUNT: AtomicU64 = AtomicU64::new(0);
    pub(crate) struct Counting;
    // SAFETY: every call goes to `System` unchanged.
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            COUNT.fetch_add(1, Ordering::Relaxed);
            System.alloc(l)
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            System.dealloc(p, l)
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
            COUNT.fetch_add(1, Ordering::Relaxed);
            System.realloc(p, l, n)
        }
    }
    #[global_allocator]
    static A: Counting = Counting;
}

fn alloc_count() -> u64 {
    #[cfg(feature = "count-allocs")]
    return counting::COUNT.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(not(feature = "count-allocs"))]
    0
}
