//! `[D]` C403: the seat that hosts next, named while the host is still there.

use super::super::{relay, InstallId};
use super::takeover::Marks;
use super::*;
use l2_net::{mark, Heir, Way};

impl Live {
    /// The host names the lowest seat still connected, again whenever that seat, its connection or
    /// the join code changes. `[I]` a world built without the lobby knows no install: nobody could come back.
    pub(super) fn name_heir(&mut self, game: &Game) {
        if !self.is_host() || game.net.installs.is_empty() || self.relay.as_ref().is_some_and(relay::Host::is_rekeying) {
            return;
        }
        let Some(&(peer, slot)) = self.peers.iter().min_by_key(|&&(_, s)| s) else { return };
        if let Some((old, ..)) = self.takeover.named.take_if(|n| n.0 != peer) {
            self.send(old, &Message::Heir(Box::new(Heir { pass: None, salt: [0; 16], marks: Vec::new() })));
            self.spend_key();
            return;
        }
        let pass = self.relay.as_ref().and_then(relay::Host::pass);
        let named = Some((peer, slot, pass.clone()));
        if self.takeover.named != named {
            self.takeover.named = named;
            self.takeover.open = None;
            let m = self.takeover.marks.get_or_insert_with(|| Marks::draw(&game.net.installs));
            let heir = Heir { pass: pass.clone(), salt: m.salt, marks: m.seats.clone() };
            self.send(peer, &Message::Heir(Box::new(heir)));
        }
        // Both: the service forgets a code nobody joined by as soon as its host is gone.
        let open = self.takeover.open.iter().cloned().map(Way::Address);
        let ways: Vec<Way> = open.chain(pass.map(|p| Way::Code { relay: p.relay, code: p.code })).collect();
        if self.takeover.ways != ways {
            self.takeover.ways = ways.clone();
            self.send_all(&Message::Ways(ways));
        }
    }

    /// A seat named before could still take the code over, in a later game of the same room too.
    pub(super) fn spend_key(&mut self) {
        if let Some(relay) = self.relay.as_mut() {
            relay.change_key();
        }
    }

    /// A seat taken back has not heard the ways.
    pub(super) fn retell(&mut self) {
        self.takeover.ways.clear();
    }

    /// Once a naming, and an address: every seat dials it.
    pub(super) fn opened(&mut self, peer: PeerId, at: String) {
        let named = self.takeover.named.as_ref().is_some_and(|n| n.0 == peer);
        if named && self.takeover.open.is_none() && at.parse::<std::net::SocketAddr>().is_ok() {
            self.takeover.open = Some(at);
        }
    }

    pub(super) fn heard_ways(&mut self, ways: Vec<Way>) {
        self.takeover.ways = ways;
    }

    /// A seat that plays by address opens a port on the interface it plays through. One that plays
    /// through the service has only the code: a port may ask the player to allow it (Windows).
    pub(super) fn inherit(&mut self, game: &Game, peer: PeerId, heir: Heir) {
        (self.takeover.will, self.takeover.spare) = (None, None);
        // A service from before C403 hands no code on.
        if heir.marks.is_empty() || (game.net.by_code && heir.pass.is_none()) {
            return;
        }
        let here = self.transport.own_addr(peer).map(|a| a.ip()).filter(|_| !game.net.by_code);
        self.takeover.spare = here.and_then(|ip| TcpTransport::listen((ip, 0)).ok());
        if let Some(at) = self.takeover.spare.as_ref().and_then(TcpTransport::local_addr) {
            self.send_all(&Message::Open(at.to_string()));
        }
        self.takeover.will = Some(heir);
    }

    /// C260: the seat this install played. A host that took over knows a mark until the player is back.
    pub(super) fn seat_of(&self, game: &mut Game, install: InstallId) -> Option<PlayerSlot> {
        if install.is_nil() {
            return None;
        }
        let known = game.net.installs.iter().find(|(_, i)| *i == install).map(|&(s, _)| s);
        known.or_else(|| {
            let m = self.takeover.marks.as_ref()?;
            let its = mark(&m.salt, &install.0);
            let slot = m.seats.iter().find(|(_, i)| *i == its)?.0;
            game.net.installs.push((slot, install));
            Some(slot)
        })
    }
}

impl Marks {
    fn draw(installs: &[(PlayerSlot, InstallId)]) -> Marks {
        let salt = InstallId::random().0;
        let known = installs.iter().filter(|(_, i)| !i.is_nil());
        Marks { salt, seats: known.map(|&(s, i)| (s, mark(&salt, &i.0))).collect() }
    }
}
