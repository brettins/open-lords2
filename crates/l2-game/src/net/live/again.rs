//! C342: a session that ends in the room. A joiner whose own game is over rests until the
//! host's ends too; then the host reopens the room on the connections it holds.

use super::*;
use l2_kingdom::victory::Outcome;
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

    /// `[D]` C402: a seat whose game is lost never sees its last battle's report (C346's `ending` in
    /// `Machine::wind_turn`), and against a computer lord no other seat may dismiss it
    /// (`command::concerns`), so the shared turn would wait for ever. A player who won reads theirs.
    /// `[V]` the original's report is each machine's own (`Screen_FrameInput` `0x0042FF10`,
    /// `00420000.c:7383-7400`).
    pub(super) fn clear_report(&mut self, game: &mut Game) {
        let reads = |r: u8| game.has_seat(r) && game.kingdom.realms[r as usize].in_play;
        let mine = |r: &crate::engagement::BattleReport| {
            let sides = [r.attacker_owner, r.defender_owner];
            sides.contains(&game.player) && !sides.iter().any(|&s| s != game.player && reads(s))
        };
        let unread = game.outcome() == Outcome::Lost && crate::turn::pending_report(game).is_some_and(mine);
        if unread && !self.dismissing {
            game.issue(crate::command::DismissReport {});
        }
        self.dismissing = unread;
    }

    /// A joiner's game is over: the computer has what is left of its realm, as on a leave,
    /// and the connection waits for the room. Asked again, the host answers, so neither
    /// side of a relayed connection falls silent (`l2_relay` drops a silent pair).
    pub(super) fn finished(&mut self, game: &mut Game, peer: PeerId) {
        if let Some(&(_, slot)) = self.peers.iter().find(|&&(p, _)| p == peer) {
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
    use crate::command::GameCommand;

    /// Ablations: `clear_report` in `Live::pump` (nothing is sent); `!self.dismissing` (it is sent
    /// every pump); the outcome test (a player still in the game loses the report unread);
    /// `reads` (a winning player's report closes unread).
    #[test]
    fn a_lost_seats_unread_report_is_dismissed_once() {
        let mut game = Game::new(1);
        game.seats = vec![(PlayerSlot::new(0), 1)];
        game.net.hosting = true;
        game.net.me = Some(PlayerSlot::new(0));
        let mut live = Live::new(TcpTransport::empty(), &mut game, 1).expect("a seat");
        let mut last = crate::turn::sync_tests::report(1);
        (last.attacker_owner, last.defender_owner) = (3, 1);
        crate::turn::leave_unread(&mut game, last.clone());
        let mut sent = |game: &mut Game| {
            live.clear_report(game);
            std::mem::take(&mut game.net.outbox)
        };
        assert_eq!(sent(&mut game), []);
        game.campaign.outcome = Outcome::Lost;
        assert_eq!(sent(&mut game), [GameCommand::from(crate::command::DismissReport {})]);
        assert_eq!(sent(&mut game), []);
        last.defender_owner = 2;
        crate::turn::leave_unread(&mut game, last);
        assert_eq!(sent(&mut game), [], "another seat's report is its own to read");
        game.seats.push((PlayerSlot::new(1), 2));
        game.kingdom.realms[2].in_play = true;
        let mut lost_to_a_player = crate::turn::sync_tests::report(1);
        (lost_to_a_player.attacker_owner, lost_to_a_player.defender_owner) = (2, 1);
        crate::turn::leave_unread(&mut game, lost_to_a_player);
        assert_eq!(sent(&mut game), [], "the winner reads it");
        game.seats.pop();

        // Through the session, the shared turn goes on.
        let mut last = crate::turn::sync_tests::report(1);
        (last.attacker_owner, last.defender_owner) = (3, 1);
        crate::turn::leave_unread(&mut game, last);
        (0..20).for_each(|_| live.pump(&mut game));
        assert!(crate::turn::pending_report(&game).is_none(), "the turn waits for a lost seat");
    }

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
