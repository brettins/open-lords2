//! C342: the room after a game. Every player still connected is seated again, not ready.
//! `[D]` ours: the original's `Net_LeaveGame` (`0x004B743B`) closes the session (#360).

use super::*;
use crate::packet::Message;

impl Lobby {
    /// The host seats a player of the last game on its old slot and connection.
    pub fn seat_again(&mut self, peer: PeerId, slot: PlayerSlot, name: &str, shield: u8) {
        if self.role != Role::Host || self.roster.get(slot).is_some() {
            return;
        }
        let shield = self.roster.free_shield(shield);
        let name = name.to_string();
        self.roster.insert_sorted(Player { slot, name, ready: false, is_host: false, shield, realm: 0 });
        self.seats.push((peer, slot));
        self.outbox.push(Outgoing { to: Some(peer), message: Message::Seated(slot) });
        self.broadcast_roster();
    }

    /// A client whose game is over asks for its seat; the host answers once it is in the room.
    pub fn ask_back(&mut self) {
        if self.role == Role::Client {
            self.outbox.push(Outgoing { to: None, message: Message::Finished });
        }
    }

    pub(super) fn on_finished(&mut self, peer: PeerId) -> Result<LobbyEvent, LobbyError> {
        let seat = self.seats.iter().find(|(p, _)| *p == peer);
        let &(_, slot) = seat.ok_or(LobbyError::Unknown(peer))?;
        for message in [Message::Seated(slot), Message::Roster(self.roster.clone())] {
            self.outbox.push(Outgoing { to: Some(peer), message });
        }
        Ok(LobbyEvent::Nothing)
    }
}
