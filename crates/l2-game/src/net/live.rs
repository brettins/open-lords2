//! The lockstep session under a played game: the app loop's half, run between frames (D-5).
//! `docs/netcode.md` §4 (input delay, stalling), §6 (dump, resync, C256), §8 *A seat that goes* (C260).

mod again;
mod chat;
mod heir;
mod search;
mod seats;
mod takeover;

use super::replay::{self, Origin, Recording};
use super::sim::{encode_net, step_game};
use super::words;
use crate::command::GameCommand;
use crate::game::Game;
use l2_net::{
    decode_all, state_hash, Advance, Canonical, Command, Config, DesyncDump, HaltReason, Message,
    Pace, PeerId, PlayerSlot, Resync, Session, Simulation, TcpTransport, Tick, Transport,
};
pub use again::Mates;
pub use l2_net::{CATCH_UP, KEEP};
pub use seats::name_of;
use std::path::PathBuf;

/// Pumps waiting before the stall is shown. `[I]` ours: §4's "short grace period".
pub const STALL_GRACE: u32 = 30;
/// Pumps a seat with an open connection stays silent before the waiting box names it:
/// five seconds. `[D]` ours, C262: past TCP's first retransmits and a window drag.
pub const QUIET: u32 = (5_000_000_000 / crate::clock::TICK_NS) as u32;
/// Pumps waiting before a silent peer is dropped: sixty seconds of ticks. `[I]` ours.
pub const TIMEOUT: u32 = (60_000_000_000 / crate::clock::TICK_NS) as u32;
/// Pumps between a stalled host's signs of life: one second. `[D]` ours, C389.
pub const BEAT: u32 = QUIET / 5;
/// Pumps a notice stays up: three seconds. `[I]` ours, C256.
pub const NOTICE: u32 = (3_000_000_000 / crate::clock::TICK_NS) as u32;

/// The world as the session steps it: the game and the dropped-payload count.
pub struct Stepper<'a> {
    pub game: &'a mut Game,
    pub malformed: &'a mut u32,
}

impl Simulation for Stepper<'_> {
    fn step(&mut self, _tick: Tick, commands: &[Command]) {
        step_game(self.game, self.malformed, commands);
        seat_battle(self.game);
    }
    fn encode_state(&self, out: &mut Canonical) {
        encode_net(self.game, *self.malformed, out);
    }
}

pub struct Live {
    pub session: Session,
    transport: TcpTransport,
    peers: Vec<(PeerId, PlayerSlot)>,
    malformed: u32,
    stalled: u32,
    /// C389: stalled pumps, a joiner's since the host last spoke, the host's since its last [`BEAT`].
    hush: u32,
    reported: bool,
    /// Where a desync dump goes; `None` is the data dir.
    pub dump_dir: Option<PathBuf>,
    pub dump: Option<(PathBuf, DesyncDump)>,
    dumped: u32,
    /// C256: the host's state for a barrier this joiner has not reached.
    pending: Option<Resync>,
    /// Resyncs this seat took part in, and the tick of the last (C256).
    pub resyncs: u32,
    pub resynced_at: Option<Tick>,
    origin: Option<(Origin, PlayerSlot, u64)>,
    /// The replay is written there on halt and drop.
    replay_dir: Option<PathBuf>,
    pub replay_path: Option<PathBuf>,
    /// C260: the join-code service, kept so a dropped player can come back by code.
    relay: Option<super::relay::Host>,
    /// C260: connections opened after `Start` that have not been seated.
    strangers: Vec<PeerId>,
    /// C260: a dropped player back on a new connection, until the host can seat it.
    rejoining: Vec<(PeerId, PlayerSlot)>,
    /// C342: joiners whose own game is over, waiting for the room; no tick goes to them.
    resting: Vec<(PeerId, PlayerSlot)>,
    /// C260: dropped seats the game waits for.
    waiting: Vec<PlayerSlot>,
    /// C262: seats silent past [`QUIET`] whose connection is still open.
    quiet: Vec<PlayerSlot>,
    /// #28: joiners already reported for a packet naming another seat.
    refused: Vec<PeerId>,
    /// C403: where this joiner's connection goes.
    host_at: Option<std::net::SocketAddr>,
    takeover: takeover::Takeover,
    /// C402: `DismissReport` is on its way for the report now pending.
    dismissing: bool,
    /// [D] #172: the host's own words for why it closed this seat, shown in place of a lost connection.
    told: Option<String>,
    /// `[D]` #26: the host's clock and delay; a joiner's goes unused.
    pace: Pace,
}

impl Live {
    /// Every seat in `game.seats` plays; this peer is `game.net.me`.
    pub fn new(transport: TcpTransport, game: &mut Game, seed: u64) -> Option<Live> {
        let me = game.net.me?;
        let slots: Vec<PlayerSlot> = game.seats.iter().map(|&(s, _)| s).collect();
        game.net.lockstep = true;
        let tables = Canonical::hash_of(&game.kingdom.tables);
        let origin = game.net.origin.as_deref().map(|o| (o.clone(), me, tables));
        let mut malformed = 0;
        let host = game.net.roster.host().map(|p| p.slot);
        let host = host.or(game.net.hosting.then_some(me));
        let mut session = {
            let sim = Stepper { game, malformed: &mut malformed };
            Session::new(Config::battle(), me, &slots, seed, &sim)
        };
        if let Some(h) = host.filter(|h| slots.contains(h)) {
            session.set_authority(h);
        }
        game.net.host = Some(session.authority());
        let mut live = Live::with(session, transport, malformed, origin);
        live.peers = game.net.seat_peers.clone();
        // #28: a connection the room never seated is a stranger, one from an earlier game
        // of this room too (C342). `[D]` a world
        // built without the lobby (tests) has no seats and binds by first packet.
        if game.net.hosting && !live.peers.is_empty() {
            let here = live.transport.peers();
            live.strangers = here.into_iter().filter(|p| !live.peers.iter().any(|&(q, _)| q == *p)).collect();
        }
        Some(live)
    }

    fn with(session: Session, mut transport: TcpTransport, malformed: u32, origin: Option<(Origin, PlayerSlot, u64)>) -> Live {
        let _ = transport.take_joined();
        let host_at = transport.peers().first().and_then(|&p| transport.peer_addr(p));
        Live {
            session,
            transport,
            peers: Vec::new(),
            malformed,
            stalled: 0,
            hush: 0,
            reported: false,
            dump_dir: None,
            dump: None,
            dumped: 0,
            pending: None,
            resyncs: 0,
            resynced_at: None,
            origin,
            replay_dir: None,
            replay_path: None,
            relay: None,
            strangers: Vec::new(),
            rejoining: Vec::new(),
            resting: Vec::new(),
            waiting: Vec::new(),
            quiet: Vec::new(),
            refused: Vec::new(),
            host_at,
            takeover: Default::default(),
            dismissing: false,
            told: None,
            pace: Pace::default(),
        }
    }

    /// Every network game the app plays is recorded (net-replay-hardening).
    pub fn record_to(&mut self, dir: PathBuf) {
        self.replay_dir = Some(dir);
    }

    /// `None` for a world not built from `Start`, which no replay can rebuild.
    pub fn record(&self) -> Option<Recording> {
        let (origin, me, tables) = self.origin.clone()?;
        let replay = self.session.replay()?.clone();
        Some(Recording { origin, me, tables, replay })
    }

    pub fn write_replay(&mut self) -> Option<std::io::Result<PathBuf>> {
        let dir = self.replay_dir.clone()?;
        let written = replay::write(&dir, &self.record()?);
        if let Ok(p) = &written {
            self.replay_path = Some(p.clone());
        }
        Some(written)
    }

    /// One pass: orders out, packets both ways, up to [`CATCH_UP`] ticks run.
    pub fn pump(&mut self, game: &mut Game) {
        self.control(game);
        self.clear_report(game);
        self.say(game);
        if !self.session.is_halted() && !self.seek(game) {
            self.name_heir(game);
            self.stage(game);
            // `[D]` #26: the host runs what its clock owes; a joiner, what is in.
            let budget = if self.is_host() { self.pace.owe().min(CATCH_UP) } else { CATCH_UP };
            let mut ran = 0;
            while ran < budget {
                self.exchange(game);
                if ran > 0 && !self.is_host() && self.session.ready() <= KEEP {
                    break;
                }
                if !self.advance(game) {
                    break;
                }
                ran += 1;
            }
            self.exchange(game);
            if self.is_host() {
                self.judge(ran);
            }
            self.diverged(game);
            self.admit(game);
        }
        game.net.waiting = self.waiting.iter().map(|&s| name_of(game, s)).collect();
        game.net.quiet = self.quiet.iter().map(|&s| name_of(game, s)).collect();
        game.net.host_silent = self.seeks() || self.settles() || self.quiet.contains(&self.session.authority());
        if let Some((_, left)) = &mut game.net.notice {
            *left = left.saturating_sub(1);
            if *left == 0 {
                game.net.notice = None;
            }
        }
        game.net.stalled = self.stalled >= STALL_GRACE && self.waiting.is_empty() && self.quiet.is_empty();
        game.net.beat.frame(self.session.tick().0);
        if let Some(reason) = self.session.halt_reason().cloned() {
            self.report(game, reason);
        }
    }

    fn stage(&mut self, game: &mut Game) {
        let mut orders = std::mem::take(&mut game.net.outbox);
        if let Some(b) = game.battle.as_deref_mut() {
            let ops = b.outbox.drain(..);
            orders.extend(ops.map(|op| GameCommand::from(crate::command::BattleOrder { op })));
        }
        for o in &orders {
            self.session.issue(Canonical::bytes_of(o));
        }
    }

    /// A new divergence is written out at once; the host then names the tick its
    /// state will be sent for, before it seals another packet (C256).
    fn diverged(&mut self, game: &mut Game) {
        if self.session.divergences() > self.dumped {
            self.dumped = self.session.divergences();
            self.evidence(game);
        }
        if let Some(at) = self.session.plan_resync() {
            self.send_all(&Message::ResyncAt(at));
        }
    }

    /// The acks go before a `ResyncAt`: a joiner that hears of the barrier first never
    /// compares the diverged tick, and writes no half of the dump (C256, #26).
    fn exchange(&mut self, game: &mut Game) {
        while let Some(packet) = self.session.next_packet() {
            self.send_all(&Message::Tick(packet));
        }
        self.diverged(game);
        loop {
            self.note_strangers();
            let Some((peer, bytes)) = self.transport.poll() else { break };
            self.mark_joined();
            let Ok(message) = decode_all::<Message>(&bytes) else { continue };
            if self.is_host() {
                self.from_joiner(game, peer, message, &bytes);
            } else {
                self.from_host(game, peer, message);
            }
        }
        let gone = self.transport.take_disconnected();
        if !gone.is_empty() {
            self.dropped(game, &gone);
        }
    }

    /// C260: the host forwards each joiner's packets to the others (a star, not a mesh).
    fn from_joiner(&mut self, game: &mut Game, peer: PeerId, message: Message, bytes: &[u8]) {
        match message {
            Message::Tick(packet) if self.is_seated(peer) => {
                if packet.from == self.session.local_slot() || !seats::admit_sender(&mut self.peers, peer, packet.from) {
                    if !self.refused.contains(&peer) {
                        self.refused.push(peer);
                        eprintln!("network: {peer:?} sent a packet as {:?}; refused (#28)", packet.from);
                    }
                    return;
                }
                self.pace.arrived(packet.tick.0, self.session.tick().0);
                let retired = self.session.is_retired(packet.from, packet.tick);
                match self.session.receive(packet) {
                    Ok(()) if !retired => self.send_but(peer, bytes),
                    Ok(()) => {}
                    Err(e) => {
                        eprintln!("network: {peer:?} sent a refused tick ({e}); its seat is removed");
                        self.remove_seat(game, peer);
                    }
                }
            }
            // [D] #172: a joiner's own protocol halt is a lost connection: the host waits and may rejoin it.
            Message::Halt(HaltReason::Protocol { .. }) if self.is_seated(peer) => {
                self.hold(game, peer);
            }
            Message::Join(j) => self.knock(game, peer, &j),
            Message::Leaving if self.is_seated(peer) => self.leaving(game, peer),
            Message::Finished => self.finished(game, peer),
            Message::ComputerPlays(slot) if self.is_seated(peer) => self.stop_waiting(game, slot),
            Message::Open(at) if self.is_seated(peer) => self.opened(peer, at),
            Message::Chat(line) if self.is_seated(peer) => self.pass_on(game, peer, line.text),
            _ => {}
        }
    }

    fn from_host(&mut self, game: &mut Game, peer: PeerId, message: Message) {
        self.hush = 0;
        match message {
            Message::Tick(packet) => {
                if self.peers.is_empty() {
                    self.peers.push((peer, self.session.authority()));
                }
                if let Err(e) = self.session.receive(packet) {
                    self.session.halt(HaltReason::Protocol { detail: e.to_string() });
                }
            }
            Message::Halt(reason) => {
                if reason == HaltReason::Left {
                    self.lose_host(game, HaltReason::Left, true);
                    if self.seeks() || self.is_host() {
                        return;
                    }
                    self.told = Some(words::host_left(&name_of(game, self.session.authority())));
                }
                self.session.halt(reason);
            }
            Message::Chat(line) => super::chat::hear(game, &line),
            Message::Heir(heir) => self.inherit(game, peer, *heir),
            Message::Ways(ways) => self.heard_ways(ways),
            Message::NoSeat(why) => {
                self.told = Some(words::no_seat(why));
                self.session.halt(HaltReason::Left);
            }
            Message::ResyncAt(at) => self.session.resync_announced(at),
            Message::Delay(d) => self.session.set_input_delay(u32::from(d).clamp(l2_net::MIN_DELAY, l2_net::MAX_DELAY)),
            Message::Resync(r) => self.pending = Some(r),
            Message::Retire { slot, from } => {
                self.session.retire(slot, from);
                self.waiting.retain(|&s| s != slot);
                self.quiet.retain(|&s| s != slot);
                let own = slot == self.session.local_slot();
                if let Some(line) = words::handed_over(&name_of(game, slot), words::fallen(game, slot)).filter(|_| !own) {
                    game.net.notice = Some((line, NOTICE));
                }
            }
            Message::Away(slot) if !self.waiting.contains(&slot) => self.waiting.push(slot),
            Message::Back(slot) => {
                self.waiting.retain(|&s| s != slot);
                self.welcome(game, slot);
            }
            _ => {}
        }
    }

    fn judge(&mut self, ran: u32) {
        self.pace.pumped(ran);
        if let Some(d) = self.pace.judge() {
            self.session.set_input_delay(d);
            self.send_all(&Message::Delay(d as u8));
        }
    }

    fn advance(&mut self, game: &mut Game) -> bool {
        let mut sim = Stepper { game: &mut *game, malformed: &mut self.malformed };
        match self.session.advance(&mut sim) {
            Advance::Stepped { .. } => {
                self.pace.stepped();
                self.stalled = 0;
                self.quiet.clear();
                true
            }
            Advance::Waiting { missing, .. } => {
                self.silent(game, &missing);
                false
            }
            Advance::Resyncing { at } => self.resync(game, at),
            Advance::Halted(_) => false,
        }
    }

    /// `Sync_Rollback` (`0x0043F5C5`) / `Sync_ResendState` (`0x0043F939`) are the
    /// original's; it rolled back first, we do not (`docs/netcode.md` §6).
    fn resync(&mut self, game: &mut Game, at: Tick) -> bool {
        if self.is_host() {
            let state = super::resync::encode(game, self.malformed);
            let hash = state_hash(&Stepper { game: &mut *game, malformed: &mut self.malformed });
            self.send_all(&Message::Resync(Resync { tick: at, hash, state }));
            self.session.resync_sent();
            self.resynced(game, at, "Resynced the other players.");
            return true;
        }
        let Some(r) = self.pending.take_if(|r| r.tick == at) else {
            self.stalled += 1;
            if self.stalled >= TIMEOUT {
                self.lose_host(game, HaltReason::Timeout, false);
            }
            return false;
        };
        if let Err(e) = super::resync::adopt(game, &mut self.malformed, &r.state) {
            self.session.halt(HaltReason::Protocol { detail: format!("the host's state: {e}") });
            return false;
        }
        seat_battle(game);
        let sim = Stepper { game: &mut *game, malformed: &mut self.malformed };
        let _ = self.session.resynced(at, r.hash, &sim);
        self.stalled = 0;
        self.resynced(game, at, "Resynced with the host.");
        true
    }

    fn resynced(&mut self, game: &mut Game, at: Tick, text: &str) {
        self.resyncs += 1;
        self.resynced_at = Some(at);
        game.net.notice = Some((text.to_string(), NOTICE));
    }

    /// C256: the replay and this seat's half of the dump, before the resync replaces
    /// the world they describe.
    fn evidence(&mut self, game: &mut Game) {
        let _ = self.write_replay();
        let sim = Stepper { game: &mut *game, malformed: &mut self.malformed };
        let Some(dump) = self.session.dump(&sim) else { return };
        match self.dump_dir.clone().or_else(dump_home).map(|d| write_dump(&d, &dump)) {
            Some(Ok(path)) => self.dump = Some((path, dump)),
            Some(Err(e)) => eprintln!("desync dump not written: {e}"),
            None => eprintln!("desync dump not written: no data directory"),
        }
    }

    /// A halt: the host gone or ended (C260), or a protocol error. Tell the others, keep the replay.
    fn report(&mut self, game: &mut Game, reason: HaltReason) {
        if std::mem::replace(&mut self.reported, true) {
            return;
        }
        self.send_all(&Message::Halt(reason.clone()));
        let _ = self.write_replay();
        let host = name_of(game, self.session.authority());
        let text = match reason {
            HaltReason::Left | HaltReason::Timeout => {
                hand_to_ai(game);
                self.told.take().unwrap_or_else(|| format!("The connection to {host}'s game was lost."))
            }
            HaltReason::Ended => {
                game.net.room = true;
                hand_to_ai(game);
                words::ended(&host)
            }
            HaltReason::Protocol { detail } => format!("The connection to the other players failed ({detail})."),
        };
        eprintln!("network game stopped at tick {}: {text}", self.session.tick().0);
        game.net.halted = Some(text);
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let _ = self.write_replay();
    }
}

/// C240: a seat that lost its host gives every other seat's realm to the AI
/// (`ai::steps` skips `is_human`), so its world goes on single-player.
fn hand_to_ai(game: &mut Game) {
    let me = game.local_realm();
    let realms: Vec<u8> = game.seats.iter().map(|&(_, r)| r).filter(|&r| r != me).collect();
    crate::turn::hand_over(game, &realms);
}

/// Clicks on this peer queue; the seat's own side is the one it draws.
fn seat_battle(game: &mut Game) {
    let me = game.player;
    let sides = crate::command::battle_sides(game);
    if let Some(b) = game.battle.as_deref_mut() {
        b.deferred = true;
        if sides.is_some_and(|(a, d)| a == me || d == me) {
            b.owner = me;
        }
    }
}

/// Beside the saves, never the install.
fn dump_home() -> Option<PathBuf> { Some(crate::saves::dir()?.parent()?.join("desync")) }

fn write_dump(dir: &std::path::Path, dump: &DesyncDump) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let name = format!("desync-t{}-slot{}.l2dd", dump.divergence.tick.0, dump.author.index());
    let path = dir.join(name);
    std::fs::write(&path, Canonical::bytes_of(dump)).map(|()| path)
}
