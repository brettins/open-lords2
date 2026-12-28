//! C342: the room after a game, on the connections the session held.

use super::super::live::Mates;
use super::*;

/// `[I]` ours: between a waiting joiner's asks. Under `l2_relay`'s hour and a home router's
/// few idle minutes.
const ASK_EVERY: Duration = Duration::from_secs(20);

impl Driver {
    fn on(mates: Mates, lobby: Lobby) -> Driver {
        let bound = mates.transport.local_addr();
        Driver {
            transport: Some(mates.transport),
            connecting: None,
            lobby,
            reach: bound.map_or_else(Vec::new, reach_of),
            mapping: None,
            mapped: None,
            port: PortMap::Off,
            relay: mates.relay,
            installs: Vec::new(),
            rejoined: None,
            turned_away: None,
            asking: None,
        }
    }

    /// The host's room, `lobby` holding its own seat, with everyone still connected in it.
    pub fn reopen(mates: Mates, lobby: Lobby, installs: &[(PlayerSlot, InstallId)]) -> Driver {
        let here = mates.players.clone();
        let mut d = Driver::on(mates, lobby.with_numbered(crate::text::default_name_stem()));
        for (peer, p) in &here {
            d.lobby.seat_again(*peer, p.slot, &p.name, p.shield);
        }
        let seated = |s: PlayerSlot| d.lobby.roster().get(s).is_some();
        d.installs = installs.iter().copied().filter(|&(s, _)| seated(s)).collect();
        d.ask_router(d.local_addr());
        d
    }

    /// A joiner's way back; it hears of its seat once the host is in the room.
    pub fn go_back(mates: Mates, lobby: Lobby) -> Driver {
        let mut d = Driver::on(mates, lobby);
        d.asking = Some(Instant::now());
        d
    }

    pub(super) fn ask_back(&mut self) {
        let Some(due) = self.asking else { return };
        if self.lobby.me().is_some() {
            self.asking = None;
        } else if Instant::now() >= due {
            self.asking = Some(Instant::now() + ASK_EVERY);
            self.lobby.ask_back();
        }
    }
}
