//! FUN_004BB978's clock half, `004b0000.c:7638` [V]:
//!
//! ```c
//! iVar3 = (100 - _g_optGameSpeed) / 10;
//! if (iVar3 < 10) { …the screen table, tick_gate…
//!   if (((iVar3 != 0) || (g_multiplayer == 0)) && (DVar1 = DVar2, local_8 < iVar3 * 10 + 2)) {
//!     local_10 = 0; DVar1 = _DAT_004e5b0c; } }
//! else local_10 = 0;
//! ```
//!
//! `local_8` is `timeGetTime() - _DAT_004E5B0C`, restamped only on a tick. Single player
//! `FUN_0043DE70` returns 1 and row 0 of `DAT_004E3260` is 160 ones [V], so neither withholds.
//! [V] measured, Wine 11.22, `_DAT_004E5B0C` sampled 3 s on the England map: every gap 12 ms at
//! speed 90 (83.3 ticks/s), 2 ms at 100 (500), 52 ms at 50 (19.2), no tick at 0. The loop
//! is never the limit. Per seat, never in the digest.

const TICK_US: u32 = crate::TICK_MS * 1000;

/// Speed 100's 2 ms, eight to our 16 ms frame.
pub const MAX_STEPS: u32 = 8;

/// [D] B280's fix: 12 ms at 90 as the original, times 2^(1/3) a notch, 0 the slowest.
const EVEN_US: [u32; 11] = [96000, 76194, 60476, 48000, 38097, 30238, 24000, 19049, 15119, 12000, 9524];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    since_us: Option<u32>,
    steps: u32,
}

impl Default for Pace {
    fn default() -> Pace {
        Pace { since_us: None, steps: 1 }
    }
}

impl Pace {
    /// `(iVar3 * 10 + 2)` ms, `None` at `iVar3 >= 10` [V]; `even` is B280's scale.
    pub fn period_us(speed: i32, even: bool) -> Option<u32> {
        let speed = speed.clamp(0, 100);
        if even {
            return Some(EVEN_US[(speed / 10) as usize]);
        }
        let q = (100 - speed) / 10;
        (q < 10).then(|| (q * 10 + 2) as u32 * 1000)
    }

    /// Steps due this frame of [`crate::TICK_MS`]. [D] the original runs at most one a frame
    /// (`local_10` is 1 in single player) on a loop far under 16 ms; ours runs up to
    /// [`MAX_STEPS`] to the same clock and carries the remainder. A gap over a frame and a
    /// period is a pause: one step, restamped, as the original.
    pub fn frame(&mut self, speed: i32, withheld: bool, even: bool) -> u32 {
        let since = self.since_us.map_or(u32::MAX, |s| s.saturating_add(TICK_US));
        self.since_us = Some(since);
        self.steps = 0;
        let Some(p) = Pace::period_us(speed, even).filter(|_| !withheld) else {
            return 0;
        };
        if since < p {
            return 0;
        }
        if since >= TICK_US + p {
            self.since_us = Some(0);
            self.steps = 1;
            return 1;
        }
        let n = (since / p).min(MAX_STEPS);
        self.since_us = Some((since - n * p).min(p - 1));
        self.steps = n;
        n
    }

    /// One step unless withheld, for a machine that does not pace by speed.
    pub fn one(&mut self, withheld: bool) -> u32 {
        self.steps = u32::from(!withheld);
        self.steps
    }

    /// This frame's count, for the battlefield's passes (`004b0000.c:6940`).
    pub fn steps(&self) -> u32 {
        self.steps
    }
}

/// B360 fixed: whether Game Speed alone has stopped the game. A network game runs on its session's tick.
pub fn says_paused(game: &crate::Game) -> bool {
    let q = &game.presentation_quirks;
    let net = game.multiplayer || game.net.lockstep;
    q.stopped_game_says_so && !net && Pace::period_us(game.prefs.game_speed, q.even_game_speed).is_none()
}

/// `Map_ScrollThrottle` (`0x004BBBE3`) in whole ticks: `q = (100 - speed) / 10`, never at
/// `q >= 10`, `q += 2` on `g_screenId == 0x10`, then `q * 12 + 2` ms [V]. Its one caller,
/// `Map_ScrollStep` (`0x00431F59`), moves the map or the battle. C284.
pub fn scroll_interval_ticks(speed: i32, move_order: bool) -> u32 {
    let q = (100 - speed.clamp(0, 100)) / 10;
    if q >= 10 {
        return u32::MAX;
    }
    let q = q + if move_order { 2 } else { 0 };
    let ms = (q * 12 + 2) as u32;
    ((ms + crate::TICK_MS / 2) / crate::TICK_MS).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `if (DAT_004eac50 == '\x10') local_c = local_c + 2;` [V]. Ablation: drop the `+ 2`
    /// and 5 becomes 3.
    #[test]
    fn the_move_order_screen_scrolls_two_rungs_slower() {
        assert_eq!(scroll_interval_ticks(60, false), 3, "50 ms");
        assert_eq!(scroll_interval_ticks(60, true), 5, "74 ms");
        assert_eq!(scroll_interval_ticks(100, true), 2, "26 ms");
        assert_eq!(scroll_interval_ticks(0, true), u32::MAX, "q >= 10 is tested before the + 2");
    }

    fn steps(speed: i32, even: bool, frames: u32) -> u32 {
        let mut p = Pace::default();
        (0..frames).map(|_| p.frame(speed, false, even)).sum()
    }

    /// FUN_004BB978 `004b0000.c:7638`, against the measured rates above.
    #[test]
    fn the_original_speeds_are_its_measured_rates() {
        let per_s = |speed| steps(speed, false, 6250).div_ceil(100);
        assert_eq!(per_s(90), 84, "12 ms: 83.3/s");
        assert_eq!(per_s(100), 500, "2 ms: eight a frame");
        assert_eq!(per_s(50), 20, "52 ms: 19.2/s");
        assert_eq!(steps(0, false, 1000), 0, "iVar3 = 10: local_10 = 0");
    }

    /// B280: the even scale keeps 90 and stops nothing.
    #[test]
    fn the_even_scale_keeps_ninety_and_never_stops() {
        let per_s = |speed| steps(speed, true, 6250).div_ceil(100);
        assert_eq!(per_s(90), 84);
        assert_eq!((per_s(0), per_s(30), per_s(60), per_s(100)), (11, 21, 42, 105));
    }

    /// `_DAT_004E5B0C` is restamped only on a tick: a withheld frame's time counts.
    #[test]
    fn a_withheld_frame_keeps_its_time() {
        let mut p = Pace::default();
        assert_eq!(p.frame(10, false, false), 1);
        assert!((0..12).all(|_| p.frame(10, true, false) == 0) && p.steps() == 0);
        assert_eq!(p.frame(10, false, false), 1, "208 ms since the stamp, over 92");
        assert!((0..5).all(|_| p.frame(10, false, false) == 0), "a whole period to the next");
    }
}
