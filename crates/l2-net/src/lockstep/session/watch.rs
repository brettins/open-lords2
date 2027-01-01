//! C475: in a battle a tick waits for the seats that fight it and the host alone; the other seats run the
//! same ticks a little later. `Net_MinPeerTickExcept` (`0x0043E330`) counts only the two sides' clocks
//! while `g_battlePhase == 2` `[V]`; the wait is ours `[D]`.

use super::*;
use crate::lockstep::SessionError;
use crate::packet::Ack;

pub(super) fn excused(slots: &[PlayerSlot], sim: &impl Simulation) -> Vec<PlayerSlot> {
    slots.iter().copied().filter(|&s| !sim.awaits(s)).collect()
}

impl Session {
    /// `[D]` never the host: every packet passes through it, and its orders hand seats over (C260).
    pub fn is_excused(&self, slot: PlayerSlot) -> bool {
        slot != self.authority && self.excused.contains(&slot)
    }

    /// The host's: a dropped seat is not waited for until [`Session::returned`]; `awaits` still decides the rest.
    pub fn dropped(&mut self, slot: PlayerSlot) {
        if !self.absent.contains(&slot) {
            self.absent.push(slot);
        }
    }

    /// The host's: `slot` is back and seals from the next tick.
    pub fn returned(&mut self, slot: PlayerSlot) {
        self.absent.retain(|&s| s != slot);
        self.owed.remove(&slot.index());
    }

    /// `[D]` ours: what bounds the wait at a battle's end, and what a seat behind must buffer.
    pub(super) fn too_far_behind(&self, slot: PlayerSlot) -> bool {
        self.local == self.authority
            && !self.absent.contains(&slot)
            && self.behind(slot) > self.config.watch_lag
    }

    /// Ticks run since `slot`'s last packet.
    fn behind(&self, slot: PlayerSlot) -> u32 {
        self.owed.get(&slot.index()).map_or(0, |&t| self.tick.0 - t)
    }

    /// The excused seats so far behind that a host standing still is waiting for them: a joiner's guess, `lead_slack` short.
    pub fn lagging(&self) -> Vec<PlayerSlot> {
        let here = |s: &PlayerSlot| self.is_excused(*s) && !self.is_retired(*s, self.tick);
        let far = |s: &PlayerSlot| self.behind(*s) + self.config.lead_slack > self.config.watch_lag;
        self.slots.iter().copied().filter(here).filter(far).collect()
    }

    /// The host runs up to `watch_lag` ahead of a seat it does not wait for; no seat runs ahead of the host.
    pub(super) fn slack(&self) -> u32 {
        let behind = if self.local == self.authority { 0 } else { self.config.watch_lag };
        self.config.lead_slack + behind
    }

    /// An excused slot's packet carries no order into the tick, here or on any seat. Ours go back to be sealed later.
    pub(super) fn pass_over(&mut self, slot: PlayerSlot, packet: Option<Vec<Command>>) {
        let Some(commands) = packet else {
            self.owed.entry(slot.index()).or_insert(self.tick.0);
            return;
        };
        self.owed.remove(&slot.index());
        if slot == self.local {
            let at = self.returned;
            self.returned += commands.len();
            self.staged.splice(at..at, commands.into_iter().map(|c| c.payload));
        }
    }

    /// A packet for a tick run without it: its hashes are still compared.
    pub(super) fn late(&mut self, packet: TickPacket) -> Result<(), SessionError> {
        let from = packet.from;
        if self.owed.get(&from.index()).is_none_or(|&t| packet.tick.0 < t) {
            return Err(SessionError::AlreadySimulated { tick: packet.tick });
        }
        let next = packet.tick.next();
        if next >= self.tick {
            self.owed.remove(&from.index());
        } else {
            self.owed.insert(from.index(), next.0);
        }
        self.hear(from, packet.acks);
        Ok(())
    }

    /// A hash for a tick already out of `history` has nothing to be compared with.
    pub(super) fn hear(&mut self, from: PlayerSlot, acks: Vec<Ack>) {
        for ack in acks {
            if ack.tick < self.tick && self.history.hash_at(ack.tick).is_none() {
                continue;
            }
            self.claims.insert((ack.tick.0, from.index()), ack.state_hash);
            self.check_claims(ack.tick);
        }
    }
}
