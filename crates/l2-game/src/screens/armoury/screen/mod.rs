#![allow(unused_imports)]

mod render;
pub use render::*;
mod armoury;
pub use armoury::*;
mod rack;
pub use rack::*;

use super::*;
use super::walker::*;
use super::tests::*;
use l2_kingdom::levy::{self, LevyRefusal};
use l2_kingdom::tables::WEAPON_TYPE_COUNT;
use l2_kingdom::unit::TroopType;
use l2_view::{text, Canvas};
use crate::input::{Event, Key, Rect};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::shell::{self, font, Pen};
use crate::widget;
use l2_view::pulses::Pulse;

/// **The armoury reads two of `Tick_Pulses`' (`0x004BBC80`) pulses**: the 20 ms
/// gate (`DAT_0058FCB0`) for the walking soldier's *position* and `g_pulse80`
/// for every frame index on either screen [V]:
///
/// | counter | wrap | what it drives |
/// |---|---|---|
/// | `DAT_0057CB10` | 8 | the soldier's walk cycle |
/// | `DAT_005AEA54` | 13 | the two torches, the second at `+13` |
/// | `DAT_005AEA48` | 24 | the weapon turning in the rack panel's well |
///
/// The torch and weapon counters are `Tick_Pulses`' own, on [`crate::Game::pulses`]. C179, C284.
pub fn step_walker(game: &mut crate::Game) -> bool {
    let p80 = game.pulses.fired(Pulse::P80);
    let mut moved = p80;
    if game.levy.walker.active && game.pulses.fired(Pulse::Gate) {
        game.levy.walker.pulse(p80);
        moved = true;
    }
    moved
}

pub struct ArmouryScreen {
    county: u8,
    status: String,
    pub outcome: Raised,
    redraw: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raised {
    None,
    Army(usize),
    Refused(LevyRefusal),
}


pub struct RackScreen {
    county: u8,
    /// `DAT_00553F20`, 1…6. Held here as well as on the order because the
    /// screen is identified by it.
    troop: u8,
    redraw: bool,
}

