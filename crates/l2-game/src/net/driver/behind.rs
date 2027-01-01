//! C402: a defeated host's session runs on behind its room, and becomes the room when no
//! joiner plays any more. `[D]` ours; `[V]` after the ending film the original closes this
//! machine's connection
//! (`Net_LeaveGame` `0x004B743B`).

use super::super::live::Live;
use super::*;

pub(super) struct Behind {
    live: Live,
    /// The session's copy: `restore_own` changes the player's.
    world: Game,
    /// The slot this host plays in; the room's host has slot 0.
    slot: PlayerSlot,
}

impl Driver {
    /// `lobby` is the room to come, the host alone in it.
    pub fn behind(live: Live, world: Game, lobby: Lobby, slot: PlayerSlot) -> Driver {
        Driver { behind: Some(Box::new(Behind { live, world, slot })), ..Driver::over(None, lobby) }
    }

    pub fn is_behind(&self) -> bool {
        self.behind.is_some()
    }

    pub fn leave_behind(&mut self) {
        if let Some(mut b) = self.behind.take() {
            b.live.leave();
        }
    }
}

/// One tick of the clock for the session behind the room: the host paces it (#26), so this
/// is called as often as `Live::pump`, not as `Driver::pump`. True once the room is open.
pub fn play_on(driver: &mut Option<Driver>) -> bool {
    let Some(b) = driver.as_mut().and_then(|d| d.behind.as_deref_mut()) else { return false };
    b.live.pump(&mut b.world);
    super::super::end::save_due(&mut b.world);
    if b.live.others_play() {
        return false;
    }
    let Some(Driver { behind: Some(b), lobby, .. }) = driver.take() else { return false };
    let mates = b.live.into_room(&b.world);
    *driver = Some(Driver::reopen(mates, lobby, &b.world.net.installs, b.slot));
    true
}
