
/// The length of one of our frames. `Battle_Frame` (`0x004B99C0`) is one frame,
/// and `Tick_Pulses` (`0x004BBC80`) gates its 20 ms from it on `Game::pulses`
/// (C179, C284), so no screen converts an animation's milliseconds. Nothing
/// below this crate may read a clock (`docs/netcode.md` D-12) and this is not
/// one: it is the length of a tick, not the time.
pub const TICK_MS: u32 = 16;

pub mod arrival;
pub mod audio;
pub mod batfield;
pub mod battlefield;
pub mod build_id;
pub mod castle;
pub mod clock;
pub mod command;
pub mod crash;
pub mod cursor;
pub mod debug_keys;
pub mod edge_scroll;
pub mod engagement;
pub mod game;
pub mod input;
pub mod install;
pub mod message;
pub mod movie;
pub mod net;
pub mod original_saves;
pub mod os;
pub mod pointer_grab;
pub mod prefs;
pub mod press;
pub mod save;
pub mod saves;
pub mod scenario;
pub mod saved_battle;
mod saved_campaign;
pub mod saved_skirmish;
pub mod screen;
pub mod screens;
pub mod season_letters;
pub mod setup;
pub mod shell;
pub mod text;
pub mod tip;
pub mod tooltip;
pub mod turn;
pub mod turn_clock;
pub mod update;
pub mod victory;
pub mod wallclock;
pub mod widget;

pub use game::{Assets, Game};
pub use input::{Event, Key};
pub use screen::{Ctx, Machine, Screen, ScreenId, Transition};
