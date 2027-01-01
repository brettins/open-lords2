//! #26, C475: the host's input delay, and whose links it is set by. `docs/netcode.md` §4 *Pacing*.

use super::*;

impl Live {
    pub(super) fn judge(&mut self, ran: u32, battle: bool) {
        self.pace.pumped(ran);
        let was = self.pace.delay();
        self.pace_battle(battle);
        let judged = self.pace.judge();
        if let Some(d) = judged.or(Some(self.pace.delay()).filter(|&d| d != was)) {
            self.session.set_input_delay(d);
            self.send_all(&Message::Delay(d as u8));
        }
    }

    /// C475: a battle is paced by its fighters, the campaign by every seat: also when a battle's last watcher goes.
    fn pace_battle(&mut self, battle: bool) {
        let (s, now) = (&self.session, self.session.tick());
        let playing = || s.slots().iter().filter(|&&p| !s.is_retired(p, now));
        if !battle {
            if let Some(before) = self.campaign.take() {
                self.pace.resume(before);
            }
        } else if self.campaign.is_none() && playing().any(|&p| s.is_excused(p)) {
            let alone = !playing().any(|&p| p != s.local_slot() && !s.is_excused(p));
            self.campaign = Some(self.pace.fight(alone));
        }
    }
}
