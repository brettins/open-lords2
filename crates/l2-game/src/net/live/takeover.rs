//! `[D]` C403: a game goes on without its host. The host names the next seat in line beforehand and
//! tells the others the way to it (`heir`); when the host is lost that seat takes over, and everyone else
//! comes back to it as a dropped player does (C260). The original's rule `[V]`: on the Sierra service
//! `Net_PumpReceive` (`0x004B8C3A`) raises `Net_OnSessionEvent` (`0x0043E6A2`) event 4,
//! `g_netIsMaster = 1`, on the lowest-numbered player left.

use super::search::{News, Search};
use super::super::{relay, words};
use super::*;
use crate::command::ToComputer;
use l2_net::{Heir, Join, Pass, Way};

/// Pumps a new host gives the others to come back before it may give their realms away. `[I]` ours.
const SETTLE: u32 = 3 * QUIET;

/// Rounds the next in line looks for the old host before it takes over: its own connection may be
/// the one that broke. `[I]` ours.
const ROUNDS: u32 = 2;

pub(super) struct Marks {
    pub salt: [u8; 16],
    pub seats: Vec<(PlayerSlot, [u8; 16])>,
}

#[derive(Default)]
pub(super) struct Takeover {
    /// The host's: whom it named, on which connection, with which code.
    pub(super) named: Option<(PeerId, PlayerSlot, Option<Pass>)>,
    /// Where that seat listens, if it plays by address.
    pub(super) open: Option<String>,
    /// The host's: what the others were last told. Theirs: what they heard.
    pub(super) ways: Vec<Way>,
    /// This seat is next in line.
    pub(super) will: Option<Heir>,
    /// The port it opened for that.
    pub(super) spare: Option<TcpTransport>,
    pub(super) search: Option<Search>,
    /// The host said goodbye.
    pub(super) goodbye: bool,
    /// Why this seat stops if the search finds nobody.
    pub(super) lost: Option<HaltReason>,
    /// Pumps this host has had no player connected.
    pub(super) alone: u32,
    /// Who each seat is, for a host that was not told their installs; the same all game.
    pub(super) marks: Option<Marks>,
    /// This host was a player first.
    pub(super) stepped_in: bool,
    /// The host lost last, on every seat that lost it, and the pumps left of [`SETTLE`].
    pub(super) settling: Option<(PlayerSlot, u32)>,
}

impl Live {
    /// The join code this host answers for.
    pub fn code(&self) -> Option<&str> {
        self.relay.as_ref().and_then(relay::Host::code)
    }

    /// The service's key to it (C403).
    pub fn pass(&self) -> Option<l2_net::Pass> {
        self.relay.as_ref().and_then(relay::Host::pass)
    }

    /// For tests: only this end of the host's line breaks; the host hears nothing of it.
    #[doc(hidden)]
    pub fn cut_alone(&mut self, game: &mut Game) {
        std::mem::forget(std::mem::replace(&mut self.transport, TcpTransport::empty()));
        self.lose_host(game, HaltReason::Left, false);
    }

    /// For tests: this seat's own connections break.
    #[doc(hidden)]
    pub fn cut(&mut self) {
        for peer in self.transport.peers() {
            self.transport.disconnect(peer);
        }
    }

    /// The old host's own address, for a seat that plays by it.
    fn old_address(&self, game: &Game) -> Option<Way> {
        self.host_at.filter(|_| !game.net.by_code).map(|at| Way::Address(at.to_string()))
    }

    pub(super) fn seeks(&self) -> bool {
        self.takeover.search.is_some() && !self.is_host()
    }

    /// The others are still finding this new host: no player may be given to the computer yet.
    pub(super) fn settles(&mut self) -> bool {
        if let Some((_, left)) = self.takeover.settling.as_mut() {
            *left = left.saturating_sub(1);
        }
        self.takeover.settling.take_if(|(_, left)| *left == 0);
        self.waiting.iter().chain(&self.quiet).any(|&s| !self.may_give(s))
    }

    /// The lost host may be given to the computer at once.
    pub(super) fn may_give(&self, slot: PlayerSlot) -> bool {
        self.takeover.settling.is_none_or(|(old, _)| old == slot)
    }

    /// `[D]` C403: a change of host is not shown. For [`QUIET`], the waiting box does not name the players
    /// who are moving to the new one, nor the host that said goodbye.
    pub(super) fn is_moving(&self, slot: PlayerSlot) -> bool {
        let quick = self.takeover.settling.is_some_and(|(_, left)| left > SETTLE - QUIET);
        let leaver = self.takeover.goodbye && self.takeover.search.as_ref().is_some_and(|s| s.pumps < QUIET);
        quick && !self.may_give(slot) || leaver && slot == self.session.authority()
    }

    /// C260's line for a player taken back. `[D]` C403: while a new host settles, only the old host's return is told.
    pub(super) fn welcome(&self, game: &mut Game, slot: PlayerSlot) {
        if self.may_give(slot) {
            game.net.notice = Some((format!("{} is back.", name_of(game, slot)), NOTICE));
        }
    }

    /// The host is gone; with `left` it said so. Its address is `at`, unless a code finds the game.
    pub(super) fn lose_host(&mut self, game: &mut Game, why: HaltReason, left: bool) {
        if self.session.is_halted() || self.takeover.search.is_some() {
            return;
        }
        if left && self.takeover.will.is_some() {
            return self.take_over(game, true);
        }
        let heir = self.takeover.will.is_some();
        let mut ways = self.takeover.ways.clone();
        let known = heir || !ways.is_empty();
        let old = self.old_address(game).filter(|_| known && !left);
        if heir {
            ways.retain(|w| matches!(w, Way::Code { .. }));
        }
        ways.splice(0..0, old);
        if ways.is_empty() {
            return match heir {
                true => self.take_over(game, false),
                false => self.session.halt(why),
            };
        }
        // Closed, so that a host which was only silent counts this seat as dropped.
        self.transport = TcpTransport::empty();
        self.peers.clear();
        self.quiet.clear();
        self.waiting = vec![self.session.authority()];
        self.stalled = 0;
        self.takeover.settling = None;
        self.takeover.goodbye = left;
        self.takeover.lost = Some(why);
        self.takeover.search = Some(Search::new(ways));
    }

    /// True while this seat has no host and no tick can run.
    pub(super) fn seek(&mut self, game: &mut Game) -> bool {
        self.look_for_the_others();
        let me = self.session.local_slot();
        let Some(search) = self.takeover.search.as_mut() else { return false };
        let (tables, install) = (&game.kingdom.tables, game.prefs.install.0);
        let name = game.net.roster.get(me).map_or_else(String::new, |p| p.name.clone());
        let hello = super::super::hello(tables, 0, PlayerSlot::new(0));
        let news = search.pump(|| Join { hello, name, shield: 0, install });
        let (rounds, spent) = (search.rounds, search.pumps >= search.budget && !search.is_held());
        match news {
            News::Seated(transport, r, by_code) => {
                self.move_to(game, transport, &r, by_code);
                return true;
            }
            News::Gone(why) => {
                self.takeover.search = None;
                self.told = Some(words::no_seat(why));
                self.session.halt(HaltReason::Left);
            }
            News::Nothing if self.is_host() => {}
            News::Nothing if self.takeover.will.is_some() && rounds >= ROUNDS => self.take_over(game, false),
            News::Nothing if spent => {
                self.takeover.search = None;
                let why = self.takeover.lost.take().unwrap_or(HaltReason::Left);
                self.session.halt(why);
            }
            News::Nothing => {}
        }
        self.seeks()
    }

    /// A host whose every player is gone may be the one that was lost: it asks at the next in
    /// line's, and goes on waiting meanwhile. A code it still holds leads back to itself. One that
    /// took over asks at the old host's, and sooner, so that two such hosts do not trade places. `[I]` ours.
    fn look_for_the_others(&mut self) {
        if !self.is_host() {
            return;
        }
        let holds = self.relay.as_ref().is_some_and(|r| r.code().is_some());
        let ways: Vec<Way> =
            self.takeover.ways.iter().filter(|w| !holds || matches!(w, Way::Address(_))).cloned().collect();
        let here = !self.peers.is_empty() || !self.rejoining.is_empty() || self.waiting.is_empty();
        if here || ways.is_empty() {
            (self.takeover.alone, self.takeover.search) = (0, None);
            return;
        }
        self.takeover.alone += 1;
        if self.takeover.alone >= if self.takeover.stepped_in { QUIET } else { 3 * QUIET } && self.takeover.search.is_none() {
            self.takeover.search = Some(Search::new(ways));
        }
    }

    /// This seat hosts from here on. Every other seat is waited for, and rejoins this world.
    fn take_over(&mut self, game: &mut Game, left: bool) {
        let old_at = self.old_address(game).filter(|_| !left);
        let Takeover { will: Some(will), spare, ways, .. } = std::mem::take(&mut self.takeover) else { return };
        let (old, me) = (self.session.authority(), self.session.local_slot());
        self.session.take_over();
        self.transport = spare.unwrap_or_else(TcpTransport::empty);
        // The code too: should the service refuse to hand it on, somebody else hosts by it.
        let code = ways.into_iter().filter(|w| matches!(w, Way::Code { .. }));
        self.takeover.ways = old_at.into_iter().chain(code).collect();
        self.takeover.stepped_in = true;
        self.takeover.settling = Some((old, SETTLE));
        self.takeover.marks = Some(Marks { salt: will.salt, seats: will.marks });
        // The world since is this seat's own: no replay of the game's `Start` rebuilds it.
        let _ = self.write_replay();
        self.origin = None;
        self.relay = will.pass.map(relay::Host::take);
        for aside in [&mut self.peers, &mut self.rejoining, &mut self.resting] {
            aside.clear();
        }
        (self.strangers, self.refused, self.quiet) = Default::default();
        (self.pending, self.stalled, self.hush, self.pace) = (None, 0, 0, Pace::default());
        game.net.hosting = true;
        game.net.host = Some(me);
        game.net.roster.set_host(me);
        game.net.installs = vec![(me, game.prefs.install)];
        super::super::own_seat(game);
        let gone: Vec<PlayerSlot> = self.session.retired().iter().map(|&(s, _)| s).collect();
        self.waiting = self.session.slots().iter().copied().filter(|s| *s != me && !gone.contains(s)).collect();
        // The old host's own order for these may be among what it never sent, and is refused now (`Claim::Host`).
        let theirs: Vec<u8> = gone.iter().filter_map(|&s| game.realm_of(s)).collect();
        for realm in theirs {
            game.issue(ToComputer { realm });
        }
        eprintln!("network: {} is gone at tick {}; this seat hosts", name_of(game, old), self.session.tick().0);
        if left {
            let (waits, line) = super::seats::goodbye(game, old);
            if !waits {
                self.to_computer(game, old);
            }
            game.net.notice = Some((line, NOTICE));
        }
    }

    /// Taken back, by the old host or the new one: this seat plays that world from here on.
    fn move_to(&mut self, game: &mut Game, transport: TcpTransport, r: &l2_net::Rejoin, by_code: bool) {
        let old = self.session.authority();
        let mine = if r.slot == self.session.local_slot() { Ok(()) } else { Err(l2_net::DAMAGED.to_string()) };
        let mut next = match mine.and_then(|()| Live::rejoin(transport, game, r)) {
            Ok(next) => next,
            Err(e) => {
                self.takeover.search = None;
                self.told = Some(words::seat_lost(&e));
                return self.session.halt(HaltReason::Left);
            }
        };
        next.dump_dir = self.dump_dir.take();
        // By the new host's world, which decided it: this seat's own may be some ticks off.
        let given = r.retired.iter().any(|&(s, _)| s == old) && !words::fallen(game, old);
        let goodbye = self.takeover.goodbye.then(|| words::left(&name_of(game, old), !given));
        next.takeover.settling = (old != r.authority).then_some((old, SETTLE));
        *self = next;
        game.net.hosting = false;
        // C431: the answer may have gone with the old host; a question that still stands is asked again.
        game.net.asked = None;
        game.net.by_code = by_code;
        game.net.installs.clear();
        game.net.roster = r.roster.clone();
        // `[D]` C403: a new host is not announced.
        let again = (old == r.authority).then(|| "Connected again.".to_string());
        game.net.notice = goodbye.or(again).map(|line| (line, NOTICE));
        eprintln!("network: back in the game at tick {}, hosted by {}", r.next.0, name_of(game, r.authority));
    }
}
