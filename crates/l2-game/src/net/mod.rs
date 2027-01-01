//! The game under lockstep. `docs/netcode.md` §5.

pub mod build;
pub mod chat;
mod driver;
mod end;
mod install;
mod link;
mod live;
pub mod relay;
pub mod replay;
pub mod resume;
pub mod resync;
mod status;
mod setup;
mod sim;
mod start;
pub mod words;

pub use driver::Driver;
pub use l2_net::DEFAULT_PORT;
pub use end::{end_session, own_seat};
pub use install::InstallId;
pub use relay::{configure as configure_relay, DEFAULT_RELAY};
pub use link::{continue_alone, lobby, restore_own, service, service_adopting, AfterHalt, Identity, Link, Phase, PortMap, Request};
pub use live::{Live, Stepper, CATCH_UP, NOTICE, QUIET, STALL_GRACE, TIMEOUT};
pub use status::{draw as draw_status, wrap, Beat};
pub use setup::Setup;

pub use sim::{encode_state, frame, NetGame};
pub(crate) use sim::awaits;
#[cfg(test)]
pub(crate) use sim::digest;
pub use resume::Resume;
pub use start::{fixes, hello, new_game, seats};
