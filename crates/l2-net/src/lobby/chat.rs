//! C386: the room's chat. A star: the host passes a joiner's line to the others.

use super::*;
use crate::chat::Chat;
use crate::packet::Message;

impl Lobby {
    /// This seat's own line, sent; `None` for a blank or overlong one, or before the host has seated it.
    pub fn say(&mut self, text: &str) -> Option<Chat> {
        let line = Chat::new(self.me()?, text)?;
        self.outbox.push(Outgoing { to: None, message: Message::Chat(line.clone()) });
        Some(line)
    }

    /// #28: the seat is the connection's, never the one the line names.
    pub(super) fn on_chat(&mut self, peer: PeerId, line: Chat) -> Result<LobbyEvent, LobbyError> {
        let &(_, from) = self.seats.iter().find(|(p, _)| *p == peer).ok_or(LobbyError::Unknown(peer))?;
        let line = Chat { from, ..line };
        for &(other, _) in self.seats.iter().filter(|(p, _)| *p != peer) {
            self.outbox.push(Outgoing { to: Some(other), message: Message::Chat(line.clone()) });
        }
        Ok(LobbyEvent::Said(line))
    }
}
