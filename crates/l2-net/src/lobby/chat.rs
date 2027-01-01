//! C386: the room's chat. A star: the host passes a joiner's line to the others.

use super::*;
use crate::chat::Chat;
use crate::packet::Message;

impl Lobby {
    /// This seat's own line, sent; `None` for a line `Chat::new` refuses, or before the host has seated it.
    pub fn say(&mut self, text: &str) -> Option<Chat> {
        let line = Chat::new(self.me()?, text)?;
        match self.role {
            Role::Host => self.tell_seats(None, &line),
            Role::Client => self.outbox.push(Outgoing { to: None, message: Message::Chat(line.clone()) }),
        }
        Some(line)
    }

    /// #28: the seat is the connection's, never the one the line names.
    pub(super) fn on_chat(&mut self, peer: PeerId, line: Chat) -> Result<LobbyEvent, LobbyError> {
        let from = self.slot_of(peer)?;
        let line = Chat { from, ..line };
        self.tell_seats(Some(peer), &line);
        Ok(LobbyEvent::Said(line))
    }

    /// Seated connections only: one that has not joined reads nothing.
    fn tell_seats(&mut self, but: Option<PeerId>, line: &Chat) {
        for &(peer, _) in self.seats.iter().filter(|(p, _)| Some(*p) != but) {
            self.outbox.push(Outgoing { to: Some(peer), message: Message::Chat(line.clone()) });
        }
    }
}
