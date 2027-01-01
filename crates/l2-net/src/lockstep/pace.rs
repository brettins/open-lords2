//! `[D]` ours, #26 (`docs/netcode.md` §4 *Pacing*): the host is the clock and sets every
//! seat's input delay.

/// Ticks one pump may run. `[D]` ours: a joiner behind the host catches up at 2× at
/// most, so the catch-up shows as a brief speed-up, not a jump.
pub const CATCH_UP: u32 = 2;
/// `[D]` ours: past its first tick a joiner keeps this many in hand, so a frame of
/// jitter does not step it 0 then 2.
pub const KEEP: u32 = 1;
/// `[D]` ours: the delay on a LAN, as before #26.
pub const MIN_DELAY: u32 = 2;
/// `[D]` ours: 384 ms, inside `Config::lead_slack`'s 64.
pub const MAX_DELAY: u32 = 24;
/// `[D]` ours: ticks the host may owe its clock; past it a stall's time is gone, not replayed.
pub const DEBT: u32 = 3;
/// `[D]` ours: pumps per judgement, 256 ms.
pub const PERIOD: u32 = 16;
/// `[D]` ours: a stall longer than this, 512 ms, is a hitch or a drop, not latency.
pub const HITCH: u32 = 32;
/// `[I]` a joiner's margin moves 2 ticks per delay step, 3 on a two-hop path: 5 stays ≥ 2.
/// Measured not to hold on a 4-seat 50 ms star, hence [`FORGET`].
pub const LOWER_AT: u32 = 5;
/// `[D]` ours: periods, 60 s, before a delay stepped down to that then stalled is tried again.
/// Without it a 4-seat 50 ms star went 9, 8, 7, 6, stalled, 8, every 15 s (measured).
pub const FORGET: u32 = 234;
/// `[D]` ours: periods of margin ≥ [`LOWER_AT`] before a step down, 5 s.
pub const CALM: u32 = 20;
/// `[D]` ours: the most one judgement raises.
pub const MAX_RAISE: u32 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pace {
    owed: u32,
    delay: u32,
    stall: u32,
    late: u32,
    margin: Option<u32>,
    pumps: u32,
    calm: u32,
    floor: u32,
    since: u32,
    lowered: bool,
    /// C475: a battle has begun that fewer seats are waited for in.
    rush: bool,
}

impl Default for Pace {
    fn default() -> Pace {
        Pace::new(MIN_DELAY)
    }
}

impl Pace {
    pub fn new(delay: u32) -> Pace {
        Pace { owed: 0, delay: delay.clamp(MIN_DELAY, MAX_DELAY), stall: 0, late: 0, margin: None, pumps: 0, calm: 0, floor: MIN_DELAY, since: 0, lowered: false, rush: false }
    }

    pub fn delay(&self) -> u32 {
        self.delay
    }

    /// C475: from here the delay is the fighters' own, found in a period or two and not in [`CALM`]s. `alone`: no
    /// other seat is waited for. The pace before it comes back with [`Pace::resume`].
    pub fn fight(&mut self, alone: bool) -> Pace {
        let before = self.clone();
        *self = Pace::new(if alone { MIN_DELAY } else { self.delay });
        (self.owed, self.rush) = (before.owed, !alone);
        before
    }

    /// `[D]` ours: the others' links are as they were, so their delay is not found again by stalling.
    pub fn resume(&mut self, before: Pace) {
        if before.delay > self.delay {
            let owed = self.owed;
            *self = Pace { owed, stall: 0, late: 0, margin: None, ..before };
        }
    }

    pub fn owe(&mut self) -> u32 {
        self.owed = (self.owed + 1).min(DEBT);
        self.owed
    }

    pub fn stepped(&mut self) {
        self.owed = self.owed.saturating_sub(1);
    }

    /// `[I]` a stall that ends within [`HITCH`] pumps was latency the delay did not cover.
    pub fn pumped(&mut self, ran: u32) {
        if ran == 0 {
            self.stall += 1;
            return;
        }
        if (1..=HITCH).contains(&self.stall) {
            self.late = self.late.max(self.stall);
        }
        self.stall = 0;
    }

    pub fn arrived(&mut self, tick: u32, now: u32) {
        let m = tick.saturating_sub(now);
        self.margin = Some(self.margin.map_or(m, |o| o.min(m)));
    }

    /// `[I]` raise fast, lower slow: *1500 Archers* (AoE, GDC 2001).
    pub fn judge(&mut self) -> Option<u32> {
        self.pumps += 1;
        if self.pumps < PERIOD {
            return None;
        }
        self.pumps = 0;
        let old = self.delay;
        self.since += 1;
        if self.since >= FORGET {
            self.floor = MIN_DELAY;
        }
        if self.late > 0 || self.margin.is_some_and(|m| m < LOWER_AT) {
            self.rush = false;
        }
        if self.late > 0 {
            if self.lowered {
                self.floor = (old + 1).min(MAX_DELAY);
                self.since = 0;
            }
            self.lowered = false;
            self.delay = (self.delay + self.late.div_ceil(2).min(MAX_RAISE)).min(MAX_DELAY);
            self.calm = 0;
        } else if self.margin.is_some_and(|m| m >= LOWER_AT) {
            self.calm += 1;
            if self.rush {
                let spare = self.margin.map_or(0, |m| m - LOWER_AT);
                self.delay = self.delay.saturating_sub(spare.div_ceil(2).max(1)).max(MIN_DELAY);
                self.calm = 0;
            } else if self.calm >= CALM && self.delay > self.floor {
                self.delay = (self.delay - 1).max(MIN_DELAY);
                self.lowered = true;
                self.calm = 0;
            }
        } else {
            self.calm = 0;
        }
        self.late = 0;
        self.margin = None;
        (self.delay != old).then_some(self.delay)
    }
}
