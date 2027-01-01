//! C342: the room after a game. Every player still connected is seated again, not ready.
//! `[D]` ours; `[V]` after an ending film the original's `Net_LeaveGame` (`0x004B743B`) closes this machine's connection.

use super::*;
use crate::packet::Message;

impl Lobby {
    /// The host seats a player of the last game on its old slot and connection.
    pub fn seat_again(&mut self, peer: PeerId, slot: PlayerSlot, name: &str, shield: u8) {
        if self.role != Role::Host || self.roster.get(slot).is_some() {
            return;
        }
        // No install: a reopened room resumes no save for `claim` to match.
        self.seat(peer, slot, name.to_string(), shield, [0; 16]);
    }

    /// A client whose game is over asks for its seat; the host answers once it is in the room.
    pub fn ask_back(&mut self) {
        if self.role == Role::Client {
            self.outbox.push(Outgoing { to: None, message: Message::Finished });
        }
    }

    pub(super) fn slot_of(&self, peer: PeerId) -> Result<PlayerSlot, LobbyError> {
        let seat = self.seats.iter().find(|(p, _)| *p == peer);
        seat.map(|&(_, slot)| slot).ok_or(LobbyError::Unknown(peer))
    }

    pub(super) fn on_finished(&mut self, peer: PeerId) -> Result<LobbyEvent, LobbyError> {
        let slot = self.slot_of(peer)?;
        for message in [Message::Seated(slot), Message::Roster(self.roster.clone())] {
            self.outbox.push(Outgoing { to: Some(peer), message });
        }
        Ok(LobbyEvent::Nothing)
    }
}
