//! C386: chat under a session, read and sent between ticks.

use super::*;
use l2_net::Chat;

impl Live {
    pub(super) fn say(&mut self, game: &mut Game) {
        for text in std::mem::take(&mut game.net.chat.say) {
            if let Some(line) = Chat::new(self.session.local_slot(), &text).filter(|_| !self.session.is_halted()) {
                super::super::chat::hear(game, &line);
                self.send_all(&Message::Chat(line));
            }
        }
    }

    /// #28: from the seat of this connection; the one the line names is not read.
    pub(super) fn pass_on(&mut self, game: &mut Game, peer: PeerId, text: String) {
        let Some(from) = self.slot_of(peer) else { return };
        let line = Chat { from, text };
        self.send_but(peer, &Canonical::bytes_of(&Message::Chat(line.clone())));
        super::super::chat::hear(game, &line);
    }
}
