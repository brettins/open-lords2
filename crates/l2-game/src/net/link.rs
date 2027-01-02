//! The lobby screen's mailbox to the app loop's [`Driver`]. Ours. Presentation
//! state: not in the save, not in `encode_state` (`docs/netcode.md` C210).

use super::{Driver, Setup, DEFAULT_PORT};
use crate::game::{Assets, Game};
use l2_kingdom::tables::Tables;
use l2_net::{PlayerSlot, Roster, Start};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// The app binds every interface; a test binds 127.0.0.1 (`net_game` `loopback`).
    Host { addr: std::net::SocketAddr },
    Join { address: String },
    Ready(bool),
    /// C263: the host seats `slot` on saved realm `realm`, 0 for none.
    Assign { slot: PlayerSlot, realm: u8 },
    Start,
    Leave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterHalt {
    /// The computer keeps the absent realms; the game goes on single-player (C240).
    Alone,
    Leave,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Idle,
    Lobby,
    /// A join's connect is running off the UI thread, to this address.
    Connecting(String),
    /// Why the host, the socket or the build said no; the lobby screen shows it.
    Failed(String),
    Started,
}

/// The host's port on its router (C252): asked of NAT-PMP, then UPnP, off the loop.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PortMap {
    /// Not hosting, or hosting on loopback.
    #[default]
    Off,
    Asking,
    Open { public: std::net::SocketAddr, via: &'static str, lifetime: u32 },
    /// No router opened it; why, in the router's words.
    Shut(String),
}

/// Who this seat is, set by the setup screen before the lobby opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub name: String,
    pub shield: u8,
    pub setup: Setup,
    /// #48: the chosen custom map's file, sent to every seat in `Start::setup`.
    pub map_file: Option<std::sync::Arc<[u8]>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Link {
    pub requests: Vec<Request>,
    pub identity: Option<Identity>,
    pub phase: Phase,
    pub roster: Roster,
    pub me: Option<PlayerSlot>,
    pub hosting: bool,
    /// C403: the seat that hosts the running game, the same on every seat; `None` is slot 0.
    pub host: Option<PlayerSlot>,
    /// Where the others reach this host, for the lobby screen.
    pub reach: Vec<std::net::SocketAddr>,
    pub port: PortMap,
    /// The host's join code (C254), once the service answered.
    pub code: Option<String>,
    /// Why there is no code, in the player's words (C254).
    pub relay: Option<String>,
    /// `[D]` #123: the host's line for a join it refused, in the room.
    pub turned_away: Option<String>,
    /// `--players n` (C253): a host starts at n ready seats, a joiner readies at once.
    pub auto: Option<u8>,
    /// What a replay rebuilds the world from.
    pub origin: Option<Box<super::replay::Origin>>,
    /// A lockstep session runs this world: `Game::issue` queues into `outbox`.
    pub lockstep: bool,
    pub outbox: Vec<crate::command::GameCommand>,
    /// #160: commands `Game::apply` refused on this seat.
    pub refused: u32,
    /// A peer's packet is overdue past `STALL_GRACE`.
    pub stalled: bool,
    /// Why the session stopped, for the dialog.
    pub halted: Option<String>,
    /// C342: the host ended the game and is in the room, which this seat may go back to.
    pub room: bool,
    /// C342: the host whose room a joiner waits for; none once it is seated.
    pub back_to: Option<String>,
    /// `[D]` the halt box's answer; the app ends the session on it.
    pub after_halt: Option<AfterHalt>,
    /// C256: a passing line, such as a resync; counts down in pumps.
    pub notice: Option<(String, u32)>,
    /// Each player whose realm a lord took this tick, and the realm; [`super::tell_who_took`] puts it in words.
    pub taken: Vec<(String, u8)>,
    /// The season `net::frame` finished, or a battle's order in either kind of game (#493), for the campaign screen to show.
    pub done: Option<Box<crate::turn::TurnOutcome>>,
    /// `[D]` C431: battles decided and not yet read here, oldest first; the world does not wait for them.
    pub reports: Vec<crate::engagement::BattleReport>,
    /// `[D]` C431: the battle question up here, the frames since it rose or was answered, and whether this seat has answered it.
    pub asked: Option<(crate::turn::Question, u32, bool)>,
    /// `FUN_0041A844`'s heartbeat, per seat.
    pub beat: super::status::Beat,
    /// C260: each seat's install, known to the host from the lobby's `Join`s.
    pub installs: Vec<(PlayerSlot, super::InstallId)>,
    /// The host's connection per seat, from the lobby: a seat lost before its first
    /// packet is waited for at once (mp-leftovers).
    pub seat_peers: Vec<(l2_net::PeerId, PlayerSlot)>,
    /// C260: dropped players the game waits for, by name.
    pub waiting: Vec<String>,
    /// `[D]` C403: the game stands while players move to a new host; no box says so.
    pub moving: bool,
    /// C262: seats silent past `QUIET` on an open connection, by name.
    pub quiet: Vec<String>,
    /// `[D]` #359: only *Leave the game* is offered: the host is the one awaited, or the others are
    /// still finding a new host (C403).
    pub host_silent: bool,
    /// C402: this host's own game is over and the room waits for the others' to end.
    pub others_play: bool,
    /// `[D]` C403: this seat plays through the join-code service, not by the host's address.
    pub by_code: bool,
    /// C260, #359: this seat's answer on the waiting box; `Live::control` acts on it.
    pub computer_plays: bool,
    /// C260: the host's `Rejoin` this world was built from; the app starts its session from it.
    pub rejoin: Option<Box<l2_net::Rejoin>>,
    /// C263: the save the host's next `Request::Host` continues.
    pub resume: Option<Box<super::Resume>>,
    /// #300: this player's own rule fixes while the world plays a host's; [`restore_own`] writes
    /// them back when the player leaves.
    pub own_fixes: Option<l2_kingdom::Quirks>,
    /// C386: this seat's chat.
    pub chat: super::chat::Talk,
}

impl Link {
    pub fn default_address() -> String {
        format!("127.0.0.1:{DEFAULT_PORT}")
    }

    /// `g_multiplayer != 0 && g_netIsMaster == 0` (`Menu_AdvancedOptions`, `0x004344F2`).
    pub fn is_joiner(&self) -> bool {
        self.lockstep && !self.hosting
    }

    /// C260, C262: the game waits for a dropped or a silent player, and the box names them.
    pub fn names_missing(&self) -> bool {
        !self.waiting.is_empty() || !self.quiet.is_empty()
    }

    /// No tick runs: somebody is missing, or on the way to a new host.
    pub fn awaits(&self) -> bool {
        self.moving || self.names_missing()
    }
}

impl Request {
    /// What the lobby screen's *Host* binds: every interface, so the LAN reaches it.
    pub fn every_interface(port: u16) -> std::net::SocketAddr {
        (std::net::Ipv4Addr::UNSPECIFIED, port).into()
    }
}

/// The app loop's half, run between ticks. Returns the new world on `Start`,
/// carrying the link across; the caller swaps it in.
pub fn service(
    driver: &mut Option<Driver>,
    game: &mut Game,
    assets: &Assets,
    tables: Tables,
) -> Option<Game> {
    let Some(start) = lobby(driver, game, assets.wall_clock, tables) else {
        return rejoined(driver, game, assets, tables);
    };
    started(driver, game, assets, start, Ok(()), tables)
}

/// [`service`], and the host's custom map (#48) joins `assets` first.
pub fn service_adopting(
    driver: &mut Option<Driver>,
    game: &mut Game,
    assets: &mut Assets,
    tables: Tables,
) -> Option<Game> {
    let Some(start) = lobby(driver, game, assets.wall_clock, tables) else {
        return rejoined(driver, game, assets, tables);
    };
    let adopted = super::start::adopt_map(assets, &start);
    if let (Ok(true), Some(file)) = (&adopted, Setup::map_file(&start.setup)) {
        crate::game::custom_maps::keep(file);
    }
    started(driver, game, assets, start, adopted.map(|_| ()), tables)
}

fn started(
    driver: &mut Option<Driver>,
    game: &mut Game,
    assets: &Assets,
    start: Start,
    adopted: Result<(), String>,
    tables: Tables,
) -> Option<Game> {
    let d = driver.as_ref()?;
    let built = adopted.and_then(|()| d.build(assets, &start, tables));
    let seat_peers = driver.as_ref()?.lobby().seats().to_vec();
    match built {
        Ok(mut world) => {
            let origin = Some(Box::new(super::replay::Origin { start }));
            let own_fixes = Some(game.own_quirks());
            // A battle nobody came back for ends in `resume::build`, and its season with it.
            let done = world.net.done.take();
            world.net =
                Link { phase: Phase::Started, requests: Vec::new(), origin, seat_peers, own_fixes, done, ..game.net.clone() };
            // `NetCmd_ReadStartGame` (`0x004419F9`) clears both chat buffers. [V]
            world.net.chat = Default::default();
            world.net.reports.clear();
            world.keep_prefs(game.prefs);
            world.tips = game.tips;
            Some(world)
        }
        Err(why) => {
            *driver = None;
            game.net.phase = Phase::Failed(why);
            None
        }
    }
}

/// C260: the host took this seat back; its world is the host's, from the `Rejoin`.
fn rejoined(driver: &mut Option<Driver>, game: &mut Game, assets: &Assets, tables: Tables) -> Option<Game> {
    let r = driver.as_mut()?.take_rejoin()?;
    let rebuilt = super::resync::rebuild(&r, tables).and_then(|mut w| {
        crate::game::custom_maps::bind(&mut w, assets.custom_maps()).map_err(|e| e.to_string())?;
        Ok(w)
    });
    match rebuilt {
        Ok(mut world) => {
            let roster = r.roster.clone();
            let own_fixes = Some(game.own_quirks());
            world.net =
                Link { phase: Phase::Started, requests: Vec::new(), roster, rejoin: Some(r), own_fixes, ..game.net.clone() };
            world.net.reports.clear();
            world.keep_prefs(game.prefs);
            world.tips = game.tips;
            world.tips.resume();
            Some(world)
        }
        Err(why) => {
            *driver = None;
            game.net.phase = Phase::Failed(format!("Could not rejoin the game: {why}"));
            None
        }
    }
}

/// The lobby half of [`service`]: requests out, roster and refusals in.
/// `Some(start)` once, on the pass the game starts.
pub fn lobby(
    driver: &mut Option<Driver>,
    game: &mut Game,
    wall_clock: Option<i64>,
    tables: Tables,
) -> Option<Start> {
    // #300: a new game plays the host's own fixes, a resumed one the save's (`Resume::fixes`);
    // a joiner's go to `Link::own_fixes`.
    let own = game.own_quirks();
    let link = &mut game.net;
    let mut joined_now = false;
    for request in std::mem::take(&mut link.requests) {
        // C386: a room's lines stay in it.
        if matches!(request, Request::Host { .. } | Request::Join { .. } | Request::Leave) {
            link.chat = Default::default();
        }
        let result = match (request, driver.as_mut(), link.identity.clone()) {
            (Request::Host { addr }, None, Some(id)) => {
                // `[I]` the host's seed, drawn as `new_game_seed` draws one.
                let seed = crate::scenario::new_game_seed(wall_clock, None);
                let hello = super::hello(&tables, seed, PlayerSlot::new(0));
                let gold = game.chosen_gold;
                let install = game.prefs.install;
                let far = game.prefs.battle_zoomed_out;
                let resume = link.resume.take();
                link.by_code = false;
                let file = resume.as_ref().map_or(id.map_file.clone(), |r| r.map_file.clone());
                let setup = id.setup.encode_with(file.as_deref());
                let fixes = resume.as_ref().map_or(own.online(), |r| r.fixes);
                Driver::host(addr, hello, &id.name, id.shield, &setup, gold, fixes).map(|d| {
                    let d = d.with_install(install).with_far_battles(far).with_relay(super::relay::configured());
                    *driver = Some(match resume {
                        Some(r) => d.with_save(*r),
                        None => d,
                    })
                })
            }
            (Request::Join { address }, None, Some(id)) => {
                // `[I]` a joiner asks for slot 0 and the host reseats it (`on_join`).
                let hello = super::hello(&tables, 0, PlayerSlot::new(0));
                let joined = Driver::join(&address, hello, &id.name, id.shield);
                link.by_code = l2_relay::as_code(&address).is_some();
                joined.map(|d| {
                    *driver = Some(d.with_install(game.prefs.install));
                    link.phase = Phase::Connecting(address);
                    link.back_to = None;
                    joined_now = true;
                })
            }
            (Request::Ready(r), Some(d), _) => d.set_ready(r),
            (Request::Assign { slot, realm }, Some(d), _) => d.assign(slot, realm),
            (Request::Start, Some(d), _) => d.start().map(|_| ()),
            (Request::Leave, _, _) => {
                if let Some(d) = driver.as_mut() {
                    d.release();
                    d.leave_behind();
                }
                *driver = None;
                link.others_play = false;
                link.phase = Phase::Idle;
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(why) = result {
            *driver = None;
            link.phase = Phase::Failed(why);
        }
    }
    let d = driver.as_mut()?;
    // #181: a join shows Connecting for one pass before its result is read.
    if joined_now {
        return None;
    }
    let started = match d.pump() {
        Ok(s) => s,
        Err(why) => {
            *driver = None;
            link.phase = Phase::Failed(why);
            return None;
        }
    };
    if link.phase == Phase::Started || d.is_connecting() {
        return None;
    }
    link.phase = Phase::Lobby;
    link.roster = d.roster().clone();
    link.me = d.me();
    if link.me.is_some() {
        link.back_to = None;
    }
    link.hosting = d.lobby().role() == l2_net::Role::Host;
    link.others_play = d.is_behind();
    link.reach = d.reach().to_vec();
    link.port = d.port().clone();
    link.code = d.code().map(String::from);
    link.relay = d.relay_status().map(String::from);
    link.turned_away = d.turned_away().map(String::from);
    link.installs = d.installs().to_vec();
    super::chat::in_room(d, link);
    if let Some(n) = link.auto {
        let me = link.me.and_then(|s| link.roster.get(s));
        let all_ready = link.roster.players.iter().all(|p| p.is_host || p.ready);
        if link.hosting && link.roster.len() >= n as usize && all_ready && link.roster.unseated().is_none() {
            link.requests.push(Request::Start);
            link.auto = None;
        } else if !link.hosting && me.is_some_and(|p| !p.ready) {
            link.requests.push(Request::Ready(true));
            link.auto = None;
        }
    }
    // The host's own `start` is not echoed back to it.
    started.or_else(|| d.lobby().started().cloned().filter(|_| link.hosting))
}

/// #300: the player has left the game, so the world's rule fixes are their own again, and
/// the bugs page and the next game read one set. Refreshes every county's grain forecast
/// as `SetQuirk::run` does (B275).
pub fn restore_own(game: &mut Game) {
    let Some(own) = game.net.own_fixes.take() else { return };
    game.kingdom.options.quirks = own;
    for id in 1..=game.kingdom.county_count {
        game.kingdom.refresh_estimates(id);
    }
}

/// `[D]` the session is over: this world is single-player from here (C240).
/// #300, C464: from here it plays by the player's own fixes, as a save they load does.
pub fn continue_alone(game: &mut Game) {
    let identity = game.net.identity.take();
    let reports = std::mem::take(&mut game.net.reports);
    game.net = Link { identity, reports, ..Link::default() };
    game.multiplayer = false;
    // C468: the game goes on alone from here, so leaving offers a save.
    game.unsaved = true;
    // C388: `Live` no longer carries this seat's clicks, so the battle's screen steps it again.
    if let Some(b) = game.battle.as_deref_mut() {
        b.deferred = false;
        b.outbox.clear();
        b.awaiting.clear();
    }
    crate::screens::options::quirks_follow_prefs(game);
}
