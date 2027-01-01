//! C260's harness: seats through the real lobby over TCP on 127.0.0.1, then their
//! sessions, pumped in one thread the way the app loop pumps them (`app_frame.rs`
//! `pump_net`, `Live::pump`, `net::end_session`).

use crate::seats::setup;
use l2_game::command::{self as cmd, Answer};
use l2_game::game::Assets;
use l2_game::net::{self, Driver, Identity, InstallId, Live, Phase, Request};
use l2_game::{turn, Game};
use l2_kingdom::tables::Tables;
use l2_net::{PeerId, TcpTransport, Tick};
use std::time::{Duration, Instant};

const NAMES: [&str; 3] = ["Matilda", "John", "Geoffrey"];
pub const PATIENCE: Duration = Duration::from_secs(30);

pub fn install(n: u8) -> InstallId {
    InstallId([0xA0 + n; 16])
}

pub struct Seat {
    pub game: Game,
    pub driver: Option<Driver>,
    pub live: Option<Live>,
    idle: u32,
    patience: u32,
}

impl Seat {
    fn new(name: &str, install: InstallId, first: Request, patience: u32) -> Seat {
        let mut game = Game::new(1);
        game.prefs.install = install;
        game.net.identity = Some(Identity { name: name.into(), shield: 2, setup: setup(), map_file: None });
        game.net.requests.push(first);
        Seat { game, driver: None, live: None, idle: 0, patience }
    }

    pub fn joiner(name: &str, n: u8, port: u16) -> Seat {
        Seat::new(name, install(n), Request::Join { address: format!("127.0.0.1:{port}") }, 40 + 15 * n as u32)
    }

    /// The players in this seat's room.
    pub fn names(&self) -> Vec<&str> {
        self.game.net.roster.players.iter().map(|p| p.name.as_str()).collect()
    }

    pub fn live(&self) -> &Live {
        self.live.as_ref().expect("a session")
    }

    pub fn tick(&self) -> u32 {
        self.live.as_ref().map_or(0, |l| l.session.tick().0)
    }

    pub fn hash_at(&self, t: Tick) -> Option<u64> {
        self.live().session.hash_at(t)
    }

    /// One app-loop pass: the lobby until a world, then the session.
    pub fn pump(&mut self, assets: &Assets) {
        if let Some(live) = self.live.as_mut() {
            live.pump(&mut self.game);
            l2_game::net::tell_who_took(&mut self.game, assets);
            net::end_session(&mut self.live, &mut self.driver, &mut self.game);
            return;
        }
        net::play_on(&mut self.driver);
        let Some(world) = net::service(&mut self.driver, &mut self.game, assets, Tables::DEFAULT) else {
            return;
        };
        self.game = world;
        let (t, relay) = self.driver.take().and_then(|d| d.into_session()).expect("a transport");
        let mut live = match self.game.net.rejoin.take() {
            Some(r) => Live::rejoin(t, &mut self.game, &r).expect("the host's world loads"),
            None => Live::new(t, &mut self.game, 0xC260).expect("a seat"),
        };
        live.keep_relay(relay);
        self.live = Some(live);
    }

    /// Ends its turn when idle and answers its own questions, as a player would.
    pub fn play(&mut self) {
        let Some(live) = self.live.as_ref() else { return };
        if live.session.is_halted() || !self.game.net.outbox.is_empty() {
            return;
        }
        let g = &mut self.game;
        let me = g.player;
        if turn::pending_question(g).is_some_and(|q| q.side_of(me).is_some()) {
            g.issue(cmd::AnswerBattle { answer: Answer::Decline });
        } else if turn::pending_report(g).is_some() && !g.outcome().is_over() {
            g.issue(cmd::DismissReport {});
        } else if !turn::turn_in_flight(g) && g.kingdom.realms[me as usize].ai_step < l2_kingdom::AI_STEP_DONE {
            self.idle += 1;
            if self.idle >= self.patience {
                self.idle = 0;
                g.issue(cmd::EndTurn {});
            }
        }
    }
}

/// A bare connection to a host's port, with no lobby behind it.
pub fn raw(port: u16) -> TcpTransport {
    let addr = format!("127.0.0.1:{port}").parse().unwrap();
    TcpTransport::connect_timeout(addr, PeerId(0), Duration::from_secs(3)).expect("a connection")
}

/// The host and its port, once its listener is up.
pub fn host(assets: &Assets) -> (Seat, u16) {
    host_of(assets, None)
}

/// C263: the host, continuing `resume` if given.
pub fn host_of(assets: &Assets, resume: Option<net::Resume>) -> (Seat, u16) {
    host_fixing(assets, resume, l2_kingdom::Quirks::FAITHFUL)
}

/// #300: the host, with its own rule fixes chosen before it hosts; with any, its battles zoomed out.
pub fn host_fixing(assets: &Assets, resume: Option<net::Resume>, fixes: l2_kingdom::Quirks) -> (Seat, u16) {
    host_through(assets, resume, fixes, "")
}

/// `relay`: the join-code service, "" for none.
fn host_through(assets: &Assets, resume: Option<net::Resume>, fixes: l2_kingdom::Quirks, relay: &str) -> (Seat, u16) {
    net::relay::configure_here(relay);
    let mut h = Seat::new("Richard", install(0), Request::Host { addr: crate::loopback::ANY_PORT }, 30);
    // C315: `Game::own_quirks` reads the prefs, not the world.
    h.game.prefs.fixes = fixes;
    h.game.prefs.battle_zoomed_out = fixes != l2_kingdom::Quirks::FAITHFUL;
    h.game.net.resume = resume.map(Box::new);
    let t0 = Instant::now();
    while t0.elapsed() < PATIENCE {
        h.pump(assets);
        if let Some(port) = h.driver.as_ref().and_then(|d| d.local_addr()).map(|a| a.port()) {
            return (h, port);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("the host never listened: {:?}", h.game.net.phase);
}

/// Pumps every seat until each has a session; joiners ready, the host starts with `n`.
pub fn start(seats: &mut [Seat], assets: &Assets, n: usize) {
    start_with(seats, assets, n, &mut || {});
}

/// [`start`] with `between` called after each seat's pump.
pub fn start_with(seats: &mut [Seat], assets: &Assets, n: usize, between: &mut dyn FnMut()) {
    let t0 = Instant::now();
    let mut readied = vec![false; seats.len()];
    let mut started = false;
    while seats.iter().any(|s| s.live.is_none()) {
        assert!(t0.elapsed() < PATIENCE, "no start: {:?}", seats.iter().map(|s| s.game.net.phase.clone()).collect::<Vec<_>>());
        for (i, s) in seats.iter_mut().enumerate() {
            s.pump(assets);
            between();
            if let Phase::Failed(why) = &s.game.net.phase {
                panic!("seat {i} failed: {why}");
            }
            let link = &mut s.game.net;
            if s.live.is_none() && link.phase == Phase::Lobby && !link.hosting && !readied[i] && link.me.is_some() {
                link.requests.push(Request::Ready(true));
                readied[i] = true;
            }
        }
        let link = &mut seats[0].game.net;
        let ready = link.roster.len() >= n && link.roster.players.iter().all(|p| p.ready);
        if seats[0].live.is_none() && link.phase == Phase::Lobby && ready && !started {
            link.requests.push(Request::Start);
            started = true;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A host and `n - 1` joiners in a game that has run a while.
pub fn game(assets: &Assets, n: u8) -> (Vec<Seat>, u16) {
    game_fixing(assets, n, l2_kingdom::Quirks::FAITHFUL)
}

/// [`game`] with every joiner in by the host's code, through the relay `at`.
pub fn game_by_code(assets: &Assets, n: u8, at: &str) -> (Vec<Seat>, String) {
    coded(assets, n, at, true)
}

/// `by_code` false: the host has a code while every joiner came by address.
pub fn coded(assets: &Assets, n: u8, at: &str, by_code: bool) -> (Vec<Seat>, String) {
    let (mut host, port) = host_through(assets, None, l2_kingdom::Quirks::FAITHFUL, at);
    let t0 = Instant::now();
    while host.game.net.code.is_none() {
        assert!(t0.elapsed() < PATIENCE, "no code: {:?}", host.game.net.phase);
        host.pump(assets);
        std::thread::sleep(Duration::from_millis(2));
    }
    let code = host.game.net.code.clone().unwrap();
    let mut seats = vec![host];
    seats.extend((1..n).map(|i| {
        let mut s = Seat::joiner(NAMES[i as usize - 1], i, port);
        s.game.net.requests.extend(by_code.then(|| Request::Join { address: code.clone() }));
        s.game.net.requests.drain(..usize::from(by_code));
        s
    }));
    start(&mut seats, assets, n as usize);
    run(&mut seats, assets, 80);
    (seats, code)
}

/// [`game`] under a host with its own rule fixes.
pub fn game_fixing(assets: &Assets, n: u8, fixes: l2_kingdom::Quirks) -> (Vec<Seat>, u16) {
    let (host, port) = host_fixing(assets, None, fixes);
    let mut seats = vec![host];
    seats.extend((1..n).map(|i| Seat::joiner(NAMES[i as usize - 1], i, port)));
    start(&mut seats, assets, n as usize);
    run(&mut seats, assets, 80);
    assert!(seats[0].tick() > 30, "the game never ran");
    (seats, port)
}

/// Plays and pumps every seat, `passes` times.
pub fn run(seats: &mut [Seat], assets: &Assets, passes: u32) {
    for _ in 0..passes {
        for s in seats.iter_mut() {
            s.play();
            s.pump(assets);
        }
    }
}

/// Runs until `done` or a few seconds, sleeping a little between passes.
pub fn until(seats: &mut [Seat], assets: &Assets, what: &str, done: impl Fn(&[Seat]) -> bool) {
    let t0 = Instant::now();
    while !done(seats) {
        assert!(t0.elapsed() < PATIENCE, "never: {what}; ticks {:?}", seats.iter().map(Seat::tick).collect::<Vec<_>>());
        run(seats, assets, 1);
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// [`until`] for one seat, the others frozen.
pub fn until_only(seat: &mut Seat, assets: &Assets, done: impl Fn(&Seat) -> bool) {
    let t0 = Instant::now();
    while !done(seat) {
        assert!(t0.elapsed() < PATIENCE, "never; {:?}", seat.game.net.phase);
        seat.pump(assets);
        std::thread::sleep(Duration::from_micros(500));
    }
}

/// The last tick every listed seat has run and still holds a hash for.
pub fn common_tick(seats: &[Seat]) -> Tick {
    Tick(seats.iter().map(Seat::tick).min().unwrap_or(0).saturating_sub(2))
}

/// One hash on a common tick, no divergence, no resync.
pub fn agree(seats: &[Seat]) {
    let t = common_tick(seats);
    assert!(seats[0].hash_at(t).is_some());
    assert!(seats.iter().all(|s| s.hash_at(t) == seats[0].hash_at(t)), "the seats disagree at {t:?}");
    assert_eq!(seats.iter().map(|s| s.live().session.divergences() + s.live().resyncs).sum::<u32>(), 0);
}

/// Pumps the seats behind until all have run the same ticks.
pub fn meet(seats: &mut [Seat], assets: &Assets) {
    for _ in 0..2_000 {
        let last = seats.iter().map(Seat::tick).max().unwrap();
        for s in seats.iter_mut().filter(|s| s.tick() < last) {
            s.pump(assets);
        }
    }
    assert!(seats.iter().all(|s| s.tick() == seats[0].tick()), "the seats never met on a tick");
}

/// A save's decode needs more than a test thread's 2 MB in a debug build; the app's
/// main thread has 8.
pub fn big_stack(body: impl FnOnce() + Send + 'static) {
    let t = std::thread::Builder::new().stack_size(32 << 20).spawn(body).expect("a thread");
    if let Err(e) = t.join() {
        std::panic::resume_unwind(e);
    }
}

/// Saves, dumps and replays go under a scratch directory, never the player's (thread-local).
pub fn scope(tag: &str) -> l2_game::saves::ScopedDir {
    let dir = std::env::temp_dir().join(format!("l2-c260-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    l2_game::saves::scoped_dir(dir.join("saves"))
}

/// `LORDS2_SHOT_DIR` set: the whole screen as `<name>.ppm`, for a person to look at.
pub fn shot(m: &mut l2_game::screen::Machine, ctx: &l2_game::screen::Ctx, name: &str) {
    let Ok(dir) = std::env::var("LORDS2_SHOT_DIR") else { return };
    let mut canvas = l2_view::Canvas::screen();
    m.draw(ctx, &mut canvas);
    let mut rgba = vec![0u8; 640 * 480 * 4];
    m.present(ctx.assets, &canvas, &mut rgba);
    let mut out = b"P6 640 480 255\n".to_vec();
    out.extend(rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]));
    std::fs::write(format!("{dir}/{name}.ppm"), out).unwrap();
}

/// C451: a report with a letter about a county of each of `realms`.
pub fn a_letter_each(g: &mut l2_game::Game, realms: &[u8]) {
    let mut report = l2_kingdom::report::SeasonReport::default();
    for &r in realms {
        let county = g.kingdom.county_ids().find(|&c| g.kingdom.counties[c].owner == r).expect("a county") as u8;
        report.message(l2_kingdom::report::Message::UnrestWarning { county });
    }
    g.last_report = Some(report);
}

pub fn reads_its_own_letters(g: &l2_game::Game) {
    let to: Vec<u8> = g.season.letters.iter().map(|r| g.kingdom.counties[usize::from(r.county)].owner).collect();
    assert_eq!(to, [g.player], "{:?}", g.season);
}
