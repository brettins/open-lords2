//! C260: seats coming and going under a game. A joiner that leaves outside a battle, or that the
//! host gives up waiting for, is handed to the computer at one tick on every seat; a
//! joiner that drops, or leaves in a battle (C388), is waited for and taken back on the same install. `docs/netcode.md` §8.

use super::*;
use crate::command::ToComputer;
use super::super::words;
use l2_net::{Join, NoSeat, Rejoin};

/// Polls a leaving seat gives its goodbye to be written: about 200 ms. `[I]` ours.
const GOODBYE: u32 = 200;

/// C260: a seat's player name: the room's, else the realm's lord.
pub fn name_of(game: &Game, slot: PlayerSlot) -> String {
    let roster = game.net.roster.get(slot).map(|p| crate::text::shown_name(&p.name).to_string());
    let realm = game.realm_of(slot).map(|r| crate::text::shown_name(&game.player_names[r as usize].as_str()).to_string());
    roster.or(realm).unwrap_or_else(|| "A player".into())
}

/// #28: a joiner speaks only for the seat the host gave its connection (`seat_peers`,
/// a rejoin), never the one its packet names. `Net_ApplyPacket` (`0x0043EAC1`) takes
/// the lord from the payload; netcode is the exception (`docs/netcode.md`).
pub(super) fn admit_sender(peers: &mut Vec<(PeerId, PlayerSlot)>, peer: PeerId, from: PlayerSlot) -> bool {
    if let Some(&(_, bound)) = peers.iter().find(|&&(p, _)| p == peer) {
        return bound == from;
    }
    if peers.iter().any(|&(_, s)| s == from) {
        return false;
    }
    peers.push((peer, from));
    true
}

impl Live {
    /// C260: a seat taken back into a game under way; `game` is `resync::rebuild`'s.
    pub fn rejoin(transport: TcpTransport, game: &mut Game, r: &Rejoin) -> Result<Live, String> {
        let mut malformed = 0;
        super::super::resync::adopt(game, &mut malformed, &r.state)?;
        seat_battle(game);
        game.net.lockstep = true;
        let sim = Stepper { game: &mut *game, malformed: &mut malformed };
        if state_hash(&sim) != r.hash {
            return Err("the host's world did not load the same here".into());
        }
        let session = Session::rejoin(Config::battle(), r, &sim);
        Ok(Live::with(session, transport, malformed, None))
    }

    /// C260: the join-code service stays open so a dropped player can come back by code.
    pub fn keep_relay(&mut self, relay: Option<super::super::relay::Host>) {
        self.relay = relay;
    }

    /// C260: a host's goodbye is `Halt(Ended)`, a joiner's `Leaving`; then every connection closes.
    pub fn leave(&mut self) {
        let bye = if self.is_host() { Message::Halt(HaltReason::Ended) } else { Message::Leaving };
        self.send_all(&bye);
        for _ in 0..GOODBYE {
            let _ = self.transport.flush();
            while self.transport.poll().is_some() {}
            if self.transport.peers().iter().all(|&p| self.transport.pending_out(p) == 0) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        for peer in self.transport.peers() {
            self.transport.disconnect(peer);
        }
    }

    pub(super) fn is_host(&self) -> bool {
        self.session.local_slot() == self.session.authority()
    }

    pub(super) fn slot_of(&self, peer: PeerId) -> Option<PlayerSlot> {
        self.peers.iter().find(|&&(p, _)| p == peer).map(|&(_, slot)| slot)
    }

    pub(super) fn is_seated(&self, peer: PeerId) -> bool {
        let aside = |v: &[(PeerId, PlayerSlot)]| v.iter().any(|&(p, _)| p == peer);
        !self.strangers.contains(&peer) && !aside(&self.rejoining) && !aside(&self.resting)
    }

    pub(super) fn note_strangers(&mut self) {
        if let Some(relay) = self.relay.as_mut() {
            for stream in relay.pump() {
                let _ = self.transport.add(stream);
            }
        }
        self.mark_joined();
    }

    /// Marks connections `poll` accepted as strangers, closed ones too; `dropped` clears them (#397).
    pub(super) fn mark_joined(&mut self) {
        for peer in self.transport.take_joined() {
            if self.is_seated(peer) {
                self.strangers.push(peer);
            }
        }
    }

    /// C260: to every seated connection; a stranger hears nothing until it is seated.
    pub(super) fn send_all(&mut self, m: &Message) {
        let bytes = Canonical::bytes_of(m);
        self.send_but(PeerId(u32::MAX), &bytes);
    }

    pub(super) fn send_but(&mut self, except: PeerId, bytes: &[u8]) {
        for peer in self.transport.peers() {
            if peer != except && self.is_seated(peer) {
                let _ = self.transport.send(peer, bytes);
            }
        }
    }

    pub(super) fn send(&mut self, peer: PeerId, m: &Message) {
        let _ = self.transport.send(peer, &Canonical::bytes_of(m));
    }

    /// C260: the waiting box's *Let the computer play*, drained here; C262 a silent seat too.
    pub(super) fn control(&mut self, game: &mut Game) {
        if std::mem::take(&mut game.net.computer_plays) && self.is_host() {
            for slot in self.held().into_iter().chain(self.quiet.clone()) {
                self.to_computer(game, slot);
            }
        }
    }

    /// C260: a closed connection. The host waits for that seat; a joiner lost its host.
    pub(super) fn dropped(&mut self, gone: &[PeerId]) {
        self.strangers.retain(|p| !gone.contains(p));
        self.rejoining.retain(|(p, _)| !gone.contains(p));
        self.resting.retain(|(p, _)| !gone.contains(p));
        if !self.is_host() {
            self.session.halt(HaltReason::Left);
            return;
        }
        let slots: Vec<PlayerSlot> = self.peers.iter().filter(|(p, _)| gone.contains(p)).map(|&(_, s)| s).collect();
        self.peers.retain(|(p, _)| !gone.contains(p));
        for slot in slots {
            self.away(slot);
        }
    }

    /// C475: the dropped seats the game stands still for now; a battle goes on without one that does not fight it.
    pub(super) fn held(&self) -> Vec<PlayerSlot> {
        self.waiting.iter().copied().filter(|&s| !self.session.is_excused(s)).collect()
    }

    fn away(&mut self, slot: PlayerSlot) {
        let tick = self.session.tick();
        if self.waiting.contains(&slot) || self.session.is_retired(slot, tick) {
            return;
        }
        self.waiting.push(slot);
        self.session.dropped(slot);
        self.send_all(&Message::Away(slot));
    }

    /// C389: a joiner stops when a stalled host has said nothing for [`TIMEOUT`],
    /// whoever's packet is missing: only the host can wait for that seat or retire it.
    pub(super) fn host_is_gone(&mut self) -> bool {
        self.hush += 1;
        let gone = !self.is_host() && self.hush >= TIMEOUT;
        if gone {
            self.session.halt(HaltReason::Timeout);
        }
        gone
    }

    /// Silent past [`QUIET`]: every seat names it (C262; a joiner names a silent host
    /// alone, whose forwarding stopped too). Past [`TIMEOUT`]: the host waits for that
    /// seat as for a drop.
    pub(super) fn silent(&mut self, missing: &[PlayerSlot]) {
        if self.host_is_gone() {
            return;
        }
        if self.is_host() && self.hush >= BEAT {
            self.hush = 0;
            self.send_all(&Message::Delay(self.session.config().input_delay as u8));
        }
        if missing.iter().all(|s| self.waiting.contains(s)) {
            self.stalled = 0;
            self.quiet.clear();
            if !self.is_host() && self.hush >= QUIET {
                self.quiet.push(self.session.authority());
            }
            return;
        }
        self.stalled += 1;
        if self.stalled >= QUIET {
            let host = self.session.authority();
            // C475: a host that still beats stands still for a seat too far behind a battle.
            let mut behind = self.session.lagging();
            behind.retain(|s| !self.waiting.contains(s));
            let waits = missing == [host] && self.hush < QUIET && !behind.is_empty();
            let missing = if waits { &behind } else { missing };
            let host_quiet = missing.contains(&host) || self.hush >= QUIET;
            self.quiet = match self.is_host() || !host_quiet {
                true => missing.iter().copied().filter(|s| !self.waiting.contains(s)).collect(),
                false => vec![host],
            };
        }
        if self.stalled < TIMEOUT {
            return;
        }
        // A joiner's time runs on `hush`: a stalled host beats (C389).
        if !self.is_host() {
            return;
        }
        for &slot in missing {
            for (peer, _) in self.peers.iter().filter(|&&(_, s)| s == slot) {
                self.transport.disconnect(*peer);
            }
            self.peers.retain(|&(_, s)| s != slot);
            self.away(slot);
        }
        self.quiet.clear();
        self.stalled = 0;
    }

    pub(super) fn leaving(&mut self, game: &mut Game, peer: PeerId) {
        let Some(slot) = self.slot_of(peer) else { return };
        let fallen = words::fallen(game, slot);
        if game.realm_of(slot).is_some_and(|r| crate::turn::battle_waits_for(game, r)) {
            self.hold(peer);
            game.net.notice = Some((words::left(&name_of(game, slot), true), NOTICE));
            return;
        }
        self.to_computer(game, slot);
        game.net.notice = Some((words::left(&name_of(game, slot), fallen), NOTICE));
    }

    /// `[D]` C260, C388: the seat is waited for, and the waiting box's *Let the computer play* alone
    /// gives its realm to the computer.
    pub(super) fn hold(&mut self, peer: PeerId) {
        self.transport.disconnect(peer);
        self.dropped(&[peer]);
    }

    /// [D] #172: a joiner's refused tick hands its seat to the computer, as a leave does (C260), and tells it why (`NoSeat::Retired`); in a battle it is waited for (C388).
    pub(super) fn remove_seat(&mut self, game: &mut Game, peer: PeerId) {
        let Some(slot) = self.slot_of(peer) else {
            self.transport.disconnect(peer);
            return;
        };
        let fallen = words::fallen(game, slot);
        if game.realm_of(slot).is_some_and(|r| crate::turn::battle_waits_for(game, r)) {
            self.hold(peer);
            game.net.notice = Some((words::removed(&name_of(game, slot), true), NOTICE));
            return;
        }
        self.send(peer, &Message::NoSeat(NoSeat::Retired));
        let _ = self.transport.flush();
        self.to_computer(game, slot);
        game.net.notice = Some((words::removed(&name_of(game, slot), fallen), NOTICE));
    }

    /// C260: the host stops expecting `slot` after what it has, tells the others, and
    /// orders the realm to the computer, which every seat runs at one tick.
    pub(super) fn to_computer(&mut self, game: &mut Game, slot: PlayerSlot) {
        let from = self.session.first_missing(slot);
        self.session.retire(slot, from);
        self.send_all(&Message::Retire { slot, from });
        self.waiting.retain(|&s| s != slot);
        self.quiet.retain(|&s| s != slot);
        if let Some(realm) = game.realm_of(slot) {
            let fallen = words::fallen(game, slot);
            game.issue(ToComputer { realm });
            if let Some(line) = words::handed_over(&name_of(game, slot), fallen) {
                game.net.notice = Some((line, NOTICE));
            }
        }
        for (peer, _) in self.peers.iter().filter(|&&(_, s)| s == slot) {
            self.transport.disconnect(*peer);
        }
        self.peers.retain(|&(_, s)| s != slot);
    }

    /// C260: a `Join` after `Start`. A dropped seat's install is taken back; one the
    /// computer took is told so; anyone else is told the game has started.
    pub(super) fn knock(&mut self, game: &mut Game, peer: PeerId, join: &Join) {
        self.strangers.retain(|&p| p != peer);
        let host = super::super::start::hello(&game.kingdom.tables, 0, PlayerSlot::new(0));
        let why = host.joinable(&join.hello);
        let mine = |i: &super::super::InstallId| !i.is_nil() && i.0 == join.install;
        let slot = game.net.installs.iter().find(|(_, i)| mine(i)).map(|&(s, _)| s);
        let retired = |s: PlayerSlot| self.session.retired().iter().any(|&(r, _)| r == s);
        let answer = match slot {
            Some(s) if retired(s) => Message::NoSeat(NoSeat::Retired),
            Some(_) if !why.is_empty() => Message::Refused(why.clone()),
            Some(s) if self.waiting.contains(&s) => {
                self.rejoining.push((peer, s));
                return;
            }
            _ => Message::NoSeat(NoSeat::Started),
        };
        let reason = match &answer {
            Message::NoSeat(n) => Ok(*n),
            _ => Err(why.as_slice()),
        };
        let line = words::turned_away(&join.name, words::late_refusal(&reason));
        if game.net.notice.as_ref().is_none_or(|(n, _)| words::is_turned_away(n)) {
            game.net.notice = Some((line, NOTICE));
        }
        self.send(peer, &answer);
        let _ = self.transport.flush();
        self.transport.disconnect(peer);
    }

    /// C260: seats a rejoining player once the host has run all that seat sent: C256's
    /// payload for the world after `next - 1`, then every packet in hand from `next`.
    pub(super) fn admit(&mut self, game: &mut Game) {
        if self.session.resync_barrier().is_some() {
            return;
        }
        let now = self.session.tick();
        let ready: Vec<(PeerId, PlayerSlot)> =
            self.rejoining.iter().copied().filter(|&(_, s)| self.session.first_missing(s) == now).collect();
        for (peer, slot) in ready {
            let state = super::super::resync::encode(game, self.malformed);
            let hash = state_hash(&Stepper { game: &mut *game, malformed: &mut self.malformed });
            let r = Rejoin {
                slot,
                authority: self.session.authority(),
                slots: self.session.slots().to_vec(),
                retired: self.session.retired(),
                seed: self.session.seed(),
                next: now,
                hash,
                roster: game.net.roster.clone(),
                state,
                delay: self.session.config().input_delay as u8,
            };
            self.send(peer, &Message::Rejoin(Box::new(r)));
            for packet in self.session.unsimulated(slot) {
                self.send(peer, &Message::Tick(packet));
            }
            for w in self.waiting.clone().into_iter().filter(|&w| w != slot) {
                self.send(peer, &Message::Away(w));
            }
            self.rejoining.retain(|&(p, _)| p != peer);
            self.session.returned(slot);
            self.waiting.retain(|&s| s != slot);
            self.send_but(peer, &Canonical::bytes_of(&Message::Back(slot)));
            self.peers.push((peer, slot));
            game.net.notice = Some((format!("{} is back.", name_of(game, slot)), NOTICE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::admit_sender;
    use l2_net::{PeerId, PlayerSlot};

    fn bound() -> Vec<(PeerId, PlayerSlot)> {
        vec![(PeerId(1), PlayerSlot::new(1)), (PeerId(2), PlayerSlot::new(2))]
    }

    /// #28. Ablation: `return bound == from;` → `return true;`.
    #[test]
    fn a_joiner_cannot_send_as_another_seat() {
        let mut peers = bound();
        assert!(admit_sender(&mut peers, PeerId(1), PlayerSlot::new(1)), "its own seat passes");
        assert!(!admit_sender(&mut peers, PeerId(1), PlayerSlot::new(2)), "another joiner's seat is refused");
        assert!(!admit_sender(&mut peers, PeerId(1), PlayerSlot::new(3)), "an unheld seat is refused too");
        assert_eq!(peers, bound(), "a refusal binds nothing");
    }

    /// #28. Ablation: the `any(|&(_, s)| s == from)` refusal.
    #[test]
    fn an_unbound_connection_cannot_claim_a_held_seat() {
        let mut peers = bound();
        assert!(!admit_sender(&mut peers, PeerId(9), PlayerSlot::new(2)));
        assert!(admit_sender(&mut peers, PeerId(9), PlayerSlot::new(3)), "a free seat binds");
        assert!(!admit_sender(&mut peers, PeerId(9), PlayerSlot::new(1)), "and holds it from then on");
    }
}
