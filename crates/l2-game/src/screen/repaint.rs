//! `[D]` ours, #223: when the frame loop paints. `App_WinMain` (`0x0040E9AB`) draws on
//! every idle pass with no wait [V] (`clock.rs`); ours paints a changed picture on any
//! wake, so a pointer move is on screen at the display's next frame and not at the next
//! 16 ms tick. Presentation only: no tick runs here.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    Nothing,
    /// Ask the window for a redraw; the picture is drawn when it comes, from the state of that moment.
    Ask,
    /// No redraw came for [`HIDDEN_TICKS`]: draw now, as every tick did before #223.
    Draw,
}

/// `[I]` a hidden window is sent no redraw; 8 ticks is 128 ms, two frames of a 15 Hz display.
pub const HIDDEN_TICKS: u32 = 8;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Repaint {
    waited: u32,
}

impl Repaint {
    /// One wake of the loop, after its `owed` ticks ran.
    pub fn wake(&mut self, dirty: bool, owed: u32) -> Paint {
        if !dirty {
            return Paint::Nothing;
        }
        self.waited = self.waited.saturating_add(owed);
        if self.waited > HIDDEN_TICKS {
            Paint::Draw
        } else {
            Paint::Ask
        }
    }

    pub fn presented(&mut self) {
        self.waited = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ablation, run: without `presented` zeroing `waited`, a shown window falls back to a draw a tick.
    #[test]
    fn a_window_that_stops_redrawing_is_drawn_on_the_tick_until_it_presents_again() {
        let mut r = Repaint::default();
        assert_eq!(r.wake(false, 1), Paint::Nothing);
        assert_eq!(r.wake(true, 0), Paint::Ask, "a pointer move between ticks asks at once");
        for _ in 0..HIDDEN_TICKS {
            assert_eq!(r.wake(true, 1), Paint::Ask);
        }
        assert_eq!(r.wake(true, 1), Paint::Draw);
        r.presented();
        for _ in 0..=HIDDEN_TICKS {
            assert_eq!(r.wake(true, 1), Paint::Ask);
            r.presented();
        }
    }
}
