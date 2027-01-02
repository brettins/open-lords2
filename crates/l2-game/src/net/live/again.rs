//! C342: a session that ends in the room. A joiner whose own game is over rests until the
//! host's ends too; then the host reopens the room on the connections it holds.

use super::*;
use l2_net::Player;

/// What the room reopens on.
pub struct Mates {
    pub transport: TcpTransport,
    pub relay: Option<super::super::relay::Host>,
    /// The host's: each player still connected. A joiner's is empty.
    pub players: Vec<(PeerId, Player)>,
}

impl Live {
    /// The host's goodbye is C260's `Halt(Ended)`; no connection closes.
    pub fn into_room(mut self, game: &Game) -> Mates {
        let host = self.is_host();
        if host {
            self.send_all(&Message::Halt(HaltReason::Ended));
            self.spend_key();
        }
        let here = self.peers.iter().chain(&self.resting).chain(&self.rejoining);
        let named = |&(peer, slot): &(PeerId, PlayerSlot)| Some((peer, game.net.roster.get(slot)?.clone()));
        let players = if host { here.filter_map(named).collect() } else { Vec::new() };
        let transport = std::mem::replace(&mut self.transport, TcpTransport::empty());
        Mates { transport, relay: self.relay.take(), players }
    }

    /// C402: a joiner is still in the game this host ran. Dropped seats alone are not waited for:
    /// no joiner is left to choose *Let the computer play*.
    pub fn others_play(&self) -> bool {
        self.is_host() && !self.session.is_halted() && !self.peers.is_empty()
    }

    /// A joiner's game is over: the computer has what is left of its realm, as on a leave,
    /// and the connection waits for the room. Asked again, the host answers, so neither
    /// side of a relayed connection falls silent (`l2_relay` drops a silent pair).
    pub(super) fn finished(&mut self, game: &mut Game, peer: PeerId) {
        if let Some(slot) = self.slot_of(peer) {
            self.peers.retain(|&(p, _)| p != peer);
            self.resting.push((peer, slot));
            self.to_computer(game, slot);
            game.net.notice = Some((words::resting(&name_of(game, slot)), NOTICE));
        } else if !self.resting.iter().any(|&(p, _)| p == peer) {
            return;
        }
        self.send(peer, &Message::Finished);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ablation: either `.chain` in `into_room`.
    #[test]
    fn every_connected_player_is_in_the_room_and_a_dropped_one_is_not() {
        let slots = || (0..5).map(PlayerSlot::new);
        let mut game = Game::new(1);
        game.seats = slots().map(|s| (s, s.index() + 1)).collect();
        game.net.hosting = true;
        game.net.me = Some(PlayerSlot::new(0));
        let player = |slot: PlayerSlot| {
            let is_host = slot.index() == 0;
            Player { slot, name: format!("P{}", slot.index()), ready: true, is_host, shield: 1, realm: 0 }
        };
        game.net.roster.players = slots().map(player).collect();
        let mut live = Live::new(TcpTransport::empty(), &mut game, 1).expect("a seat");
        let at = |n: u8| (PeerId(n as u32 + 10), PlayerSlot::new(n));
        (live.peers, live.resting, live.rejoining) = (vec![at(1)], vec![at(2)], vec![at(3)]);
        live.waiting = vec![PlayerSlot::new(4)];
        let back: Vec<_> = live.into_room(&game).players.into_iter().map(|(p, m)| (p, m.slot)).collect();
        assert_eq!(back, [at(1), at(2), at(3)]);
    }
}
