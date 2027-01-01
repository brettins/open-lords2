mod screen;
pub use screen::*;
mod drawing;
pub(super) mod icons;
pub use drawing::*;
mod helpers;
pub use helpers::*;
mod overview;
pub(super) use overview::Overview;
mod outcome;
use outcome::draw_outcome;
pub(crate) use outcome::{looks_on, outcome_window};

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Banner {
    /// `DAT_004E5B18`, 0 … 7.
    pub(super) phase: u8,
}

impl Banner {
    /// `BattleBanner_Draw` (`0x004BD574`) steps it on `g_pulse80`, `Tick_Pulses`' (`0x004BBC80`). C284.
    pub(super) fn step(&mut self, pulses: &l2_view::pulses::Pulses) -> bool {
        if !pulses.fired(l2_view::pulses::Pulse::P80) {
            return false;
        }
        self.phase = (self.phase + 1) % l2_view::scene::BANNER_PHASES;
        true
    }
}
