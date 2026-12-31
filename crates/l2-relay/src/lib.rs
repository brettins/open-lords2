//! The join-code relay, protocol v1 (`docs/netcode.md` §7 *Join codes and the
//! relay*, C254). A host holds a control connection and is given a code; a
//! joiner names the code; the relay pairs the two and copies bytes.

pub mod client;
mod finish;
mod limits;
pub mod protocol;
mod pipe;
mod rand;
mod server;
mod session;

pub use finish::{Handle, RESTARTING};
pub use limits::{CODES_PER_IP, CONNECTIONS, CONNECTIONS_PER_IP, SMALLEST_GAME};
pub use protocol::{as_code, Word, ALPHABET, CODE_LEN, LINE_MAX, TOKEN_LEN, VERSION};
pub use server::{Config, Relay};
