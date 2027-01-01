
mod again;
mod chat;
mod lobby;
mod codec;
mod resume;
pub use codec::*;
pub use resume::SavedRealm;

use crate::command::{PlayerSlot, MAX_PLAYERS};
use crate::packet::{Hello, Mismatch};
use crate::transport::PeerId;

pub const MAX_NAME: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    pub slot: PlayerSlot,
    pub name: String,
    pub ready: bool,
    pub is_host: bool,
    /// The colour claimed on setup page 4, 1..=5; the host arbitrates it as
    /// `FUN_00432FAB` (`0x00432FAB`) does its claim table. `docs/netcode.md` D-3b.
    pub shield: u8,
    /// C263: the saved realm a resumed game seats this player on; 0 for none.
    pub realm: u8,
}

pub const SHIELDS: u8 = 5;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Roster {
    pub players: Vec<Player>,
    /// C263: a resumed game's realms; empty for a new one.
    pub saved: Vec<SavedRealm>,
    /// #300: the rule fixes this game plays, `Quirks::bits`. The host's, and every
    /// peer builds from it (`docs/netcode.md` D-12).
    pub fixes: u64,
    /// #300: the battlefield zoom every seat plays at (C291), the host's choice.
    pub far_battles: bool,
}

impl Roster {
    pub fn slots(&self) -> Vec<PlayerSlot> {
        self.players.iter().map(|p| p.slot).collect()
    }

    /// C403: `slot` hosts from here on.
    pub fn set_host(&mut self, slot: PlayerSlot) {
        self.players.iter_mut().for_each(|p| p.is_host = p.slot == slot);
    }

    pub fn host(&self) -> Option<&Player> {
        self.players.iter().find(|p| p.is_host)
    }

    pub fn get(&self, slot: PlayerSlot) -> Option<&Player> {
        self.players.iter().find(|p| p.slot == slot)
    }

    pub fn len(&self) -> usize {
        self.players.len()
    }

    pub fn is_empty(&self) -> bool {
        self.players.is_empty()
    }

    pub fn all_ready(&self) -> bool {
        self.players.len() >= 2 && self.players.iter().all(|p| p.ready)
    }

    fn insert_sorted(&mut self, player: Player) {
        let at = self
            .players
            .partition_point(|p| p.slot.index() < player.slot.index());
        self.players.insert(at, player);
    }

    /// `FUN_00432FAB` ignores a click on a colour somebody holds; a seat that
    /// asked for a held or invalid one gets the lowest free. `[I]` the fallback.
    fn free_shield(&self, wanted: u8) -> u8 {
        let held = |s: u8| self.players.iter().any(|p| p.shield == s);
        if (1..=SHIELDS).contains(&wanted) && !held(wanted) {
            return wanted;
        }
        (1..=SHIELDS).find(|&s| !held(s)).unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    pub seed: u64,
    pub roster: Roster,
    /// The host's `g_startingGoldChosen` from its last game: an unseated realm
    /// keeps it (`FUN_0049C995`, `0x0049C995`), and it is process state.
    pub unseated_gold: i32,
    /// The host's map slot and options, opaque here; `l2_game::net::Setup` reads it.
    pub setup: Vec<u8>,
    /// C263: the host's save every peer builds from; empty for a new game.
    pub save: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LobbyError {
    Incompatible(Vec<Mismatch>),
    Full,
    SlotTaken(PlayerSlot),
    BadName(String),
    WrongRole,
    Unknown(PeerId),
    AlreadyStarted,
    /// [D] #172: one connection holds one seat.
    AlreadySeated(PlayerSlot),
    /// C263: no saved realm of that number.
    NoRealm(u8),
    /// C263: a resumed game cannot start with this player unseated.
    Unseated(String),
}

impl core::fmt::Display for LobbyError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            LobbyError::Incompatible(ms) => {
                write!(f, "cannot play together: ")?;
                for (i, m) in ms.iter().enumerate() {
                    if i > 0 {
                        write!(f, "; ")?;
                    }
                    write!(f, "{m}")?;
                }
                Ok(())
            }
            LobbyError::Full => write!(f, "the game is full"),
            LobbyError::SlotTaken(s) => write!(f, "{s} is already taken"),
            LobbyError::BadName(n) => write!(f, "unusable player name '{n}'"),
            LobbyError::WrongRole => write!(f, "that message is not the sender's to send"),
            LobbyError::Unknown(p) => write!(f, "no player joined from {p:?}"),
            LobbyError::AlreadyStarted => write!(f, "the game has already started"),
            LobbyError::AlreadySeated(s) => write!(f, "this connection already holds {s}"),
            LobbyError::NoRealm(r) => write!(f, "the saved game has no realm {r}"),
            LobbyError::Unseated(n) => write!(f, "{n} has no realm in the saved game"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LobbyEvent {
    Nothing,
    Joined(PlayerSlot),
    Left(PlayerSlot),
    ReadyChanged(PlayerSlot),
    RosterReplaced,
    Started(Start),
    /// C386.
    Said(crate::chat::Chat),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Host,
    Client,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    pub to: Option<PeerId>,
    pub message: crate::packet::Message,
}

#[derive(Debug, Clone)]
pub struct Lobby {
    role: Role,
    identity: Hello,
    name: String,
    roster: Roster,
    seats: Vec<(PeerId, PlayerSlot)>,
    outbox: Vec<Outgoing>,
    started: Option<Start>,
    shield: u8,
    unseated_gold: i32,
    setup: Vec<u8>,
    install: [u8; 16],
    save: Vec<u8>,
    seat: Option<PlayerSlot>,
    /// `[D]` #365: the stem of the default name a host renumbers; empty renumbers nothing.
    numbered: String,
}

fn holds(roster: &Roster, name: &str) -> bool {
    roster.players.iter().any(|p| p.name.trim_end() == name.trim_end())
}

fn check_name(name: String, roster: &Roster) -> Result<String, LobbyError> {
    if name.is_empty() || name.len() > MAX_NAME || holds(roster, &name) {
        return Err(LobbyError::BadName(name));
    }
    Ok(name)
}

/// `[D]` #365: a held "<stem><digits>" takes the lowest free number and keeps its padding;
/// any other held name is the player's own and stays refused.
fn renumbered(name: &str, roster: &Roster, numbered: &str) -> Option<String> {
    let bare = name.trim_end();
    let stem = bare.trim_end_matches(|c: char| c.is_ascii_digit());
    if numbered.is_empty() || stem != numbered || stem.len() == bare.len() {
        return None;
    }
    (1..=MAX_PLAYERS + 1)
        .map(|n| format!("{:<width$}", format!("{stem}{n}"), width = name.len()))
        .find(|s| s.len() <= MAX_NAME && !holds(roster, s))
}

