//! `[I]` a model: how one-way latency sets the game's speed, `Live::pump` (`l2-game/src/net/live.rs`)
//! replayed over a simulated star network, with the host's `Pace` (#26) or without.
//! `cargo test -p l2-net --test latency -- --ignored --nocapture` prints the table.

mod common;

use common::{Order, ToySim};
use l2_net::{Advance, Config, Pace, PlayerSlot, Session, TickPacket, CATCH_UP, KEEP};
use std::collections::VecDeque;

/// `TICK_MS`, `l2-game/src/lib.rs:8`.
const FRAME_US: u64 = 16_000;
/// `[V]` `CATCH_UP` before #26: `live.rs:26` at 27fab359.
const OLD_CATCH_UP: u32 = 4;

#[derive(Clone)]
enum Msg {
    Tick(TickPacket),
    Delay(u32),
}

struct Peer {
    session: Session,
    sim: ToySim,
    pace: Pace,
    mailbox: VecDeque<(u64, Msg)>,
    last_ready: u64,
    phase: u64,
    idle: u32,
    uneven: u32,
}

struct Net {
    peers: Vec<Peer>,
    one_way_us: u64,
    jitter_us: u64,
    rng: u64,
    paced: bool,
}

impl Net {
    fn new(seats: usize, one_way_us: u64, jitter_us: u64, paced: bool) -> Net {
        let slots: Vec<PlayerSlot> = (0..seats as u8).map(PlayerSlot::new).collect();
        let peers = slots
            .iter()
            .map(|&me| {
                let sim = ToySim::new(7, 4);
                Peer {
                    session: Session::new(Config::battle(), me, &slots, 7, &sim),
                    sim,
                    pace: Pace::default(),
                    mailbox: VecDeque::new(),
                    last_ready: 0,
                    phase: (me.index() as u64 * 5_300) % FRAME_US,
                    idle: 0,
                    uneven: 0,
                }
            })
            .collect();
        Net { peers, one_way_us, jitter_us, rng: 0x9E37_79B9_7F4A_7C15, paced }
    }

    fn delay(&mut self) -> u64 {
        self.rng = self.rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let j = if self.jitter_us == 0 { 0 } else { (self.rng >> 33) % (self.jitter_us + 1) };
        self.one_way_us + j
    }

    /// TCP keeps order: a message is never ready before the one sent ahead of it.
    fn post(&mut self, to: usize, now: u64, m: Msg) {
        let at = (now + self.delay()).max(self.peers[to].last_ready);
        self.peers[to].last_ready = at;
        self.peers[to].mailbox.push_back((at, m));
    }

    /// `send_all`: the host to every joiner, a joiner to the host only (C260 star).
    fn send_all(&mut self, from: usize, now: u64, m: Msg) {
        if from == 0 {
            for to in 1..self.peers.len() {
                self.post(to, now, m.clone());
            }
        } else {
            self.post(0, now, m);
        }
    }

    /// `[I]` models `Live::exchange`: the host forwards with `send_but`, `from_joiner` measures.
    fn exchange(&mut self, me: usize, now: u64) {
        while let Some(p) = self.peers[me].session.next_packet() {
            self.send_all(me, now, Msg::Tick(p));
        }
        while self.peers[me].mailbox.front().is_some_and(|(at, _)| *at <= now) {
            let (_, m) = self.peers[me].mailbox.pop_front().unwrap();
            let p = &mut self.peers[me];
            match m {
                Msg::Delay(d) => p.session.set_input_delay(d),
                Msg::Tick(packet) => {
                    let sender = packet.from.index() as usize;
                    if me == 0 {
                        p.pace.arrived(packet.tick.0, p.session.tick().0);
                    }
                    p.session.receive(packet.clone()).expect("an honest packet");
                    if me == 0 {
                        for to in (1..self.peers.len()).filter(|&to| to != sender) {
                            self.post(to, now, Msg::Tick(packet.clone()));
                        }
                    }
                }
            }
        }
    }

    /// `[I]` models `Live::pump`, then the host's `Live::judge`.
    fn pump(&mut self, me: usize, now: u64, click: bool) {
        if click {
            self.peers[me].session.issue(Order::Attack { unit: 1 }.payload());
        }
        let host = me == 0 && self.paced;
        let budget = match (host, self.paced) {
            (true, _) => self.peers[me].pace.owe().min(CATCH_UP),
            (false, true) => CATCH_UP,
            (false, false) => OLD_CATCH_UP,
        };
        let mut ran = 0;
        while ran < budget {
            self.exchange(me, now);
            let p = &mut self.peers[me];
            if self.paced && me != 0 && ran > 0 && p.session.ready() <= KEEP {
                break;
            }
            match p.session.advance(&mut p.sim) {
                Advance::Stepped { .. } => p.pace.stepped(),
                Advance::Waiting { .. } => break,
                other => panic!("{other:?}"),
            }
            ran += 1;
        }
        self.exchange(me, now);
        let p = &mut self.peers[me];
        p.idle += (ran == 0) as u32;
        p.uneven += (ran != 1) as u32;
        if host {
            p.pace.pumped(ran);
            if let Some(d) = p.pace.judge() {
                p.session.set_input_delay(d);
                self.send_all(0, now, Msg::Delay(d));
            }
        }
    }
}

struct Run {
    speed: f64,
    idle: f64,
    uneven: f64,
    delay: u32,
}

fn run(seats: usize, one_way_ms: u64, jitter_ms: u64, seconds: u64, paced: bool) -> Run {
    let mut net = Net::new(seats, one_way_ms * 1000, jitter_ms * 1000, paced);
    let frames = seconds * 1_000_000 / FRAME_US;
    let mut events: Vec<(u64, usize)> = (0..frames)
        .flat_map(|k| (0..seats).map(move |p| (k, p)))
        .map(|(k, p)| (k * FRAME_US + net.peers[p].phase, p))
        .collect();
    events.sort();
    let half = events.len() / 2;
    let mut at_half = 0;
    for (n, &(now, p)) in events.iter().enumerate() {
        if n == half {
            at_half = net.peers.iter().map(|p| p.session.tick().0).min().unwrap();
            for p in &mut net.peers {
                (p.idle, p.uneven) = (0, 0);
            }
        }
        net.pump(p, now, p == seats - 1 && n % 40 == 0);
    }
    let slowest = net.peers.iter().map(|p| p.session.tick().0).min().unwrap();
    let worst = |f: fn(&Peer) -> u32| net.peers.iter().map(f).max().unwrap() as f64 / (frames / 2) as f64;
    Run {
        speed: (slowest - at_half) as f64 / (frames / 2) as f64,
        idle: worst(|p| p.idle),
        uneven: worst(|p| p.uneven),
        delay: net.peers[0].session.config().input_delay,
    }
}

#[test]
#[ignore = "a measurement: prints the table"]
fn speed_against_one_way_latency() {
    println!("seats  one-way  jitter   before    after  delay  idle  uneven");
    for seats in [2, 5] {
        for one_way in [0, 8, 16, 24, 32, 50, 75, 100, 150] {
            for jitter in [0, 10] {
                let b = run(seats, one_way, jitter, 60, false);
                let a = run(seats, one_way, jitter, 60, true);
                println!(
                    "{seats:>5}  {one_way:>4} ms  {jitter:>3} ms  {:>6.0}%  {:>6.0}%  {:>5}  {:>3.0}%  {:>5.0}%",
                    b.speed * 100.0,
                    a.speed * 100.0,
                    a.delay,
                    a.idle * 100.0,
                    a.uneven * 100.0
                );
            }
        }
    }
}

/// Ablation: `paced` off (the code before #26: 36 % here).
#[test]
fn five_seats_on_a_jittery_50_ms_star_run_in_real_time() {
    let r = run(5, 50, 10, 30, true);
    assert!((0.98..=1.01).contains(&r.speed), "{:.1} % of real time", r.speed * 100.0);
    assert!(r.uneven < 0.05, "{:.1} % of frames did not step once", r.uneven * 100.0);
}

#[test]
fn on_a_lan_the_game_runs_in_real_time_not_four_times_it() {
    let r = run(2, 0, 0, 30, true);
    assert!((0.98..=1.01).contains(&r.speed), "{:.1} % of real time", r.speed * 100.0);
    assert_eq!(r.delay, l2_net::MIN_DELAY);
}
