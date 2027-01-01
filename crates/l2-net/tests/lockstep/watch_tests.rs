//! C475: while two seats fight, no tick waits for the others, and every seat still runs every tick alike.

use super::common::{Order, ToySim};
use l2_net::{Advance, Canonical, Command, Config, PlayerSlot, Rejoin, Roster, Session, SessionError, Simulation, Tick, TickPacket};
use std::collections::VecDeque;

const HOST: usize = 0;
const WATCHER: usize = 2;
/// The ticks run while seats 0 and 1 fight: the worlds after 29 to 199.
const FIGHT: std::ops::Range<u32> = 30..200;
const AGAIN: std::ops::Range<u32> = 230..260;
const LAG: u32 = 40;

#[derive(Clone)]
struct World {
    toy: ToySim,
    fighters: [u8; 2],
    orders: Vec<(u32, u8, u32)>,
}

impl Simulation for World {
    fn step(&mut self, tick: Tick, commands: &[Command]) {
        self.orders.extend(commands.iter().map(|c| (tick.0, c.slot.index(), u32::from_le_bytes(c.payload[1..5].try_into().unwrap()))));
        self.toy.step(tick, commands);
    }
    fn encode_state(&self, out: &mut Canonical) {
        self.toy.encode_state(out);
    }
    fn awaits(&self, slot: PlayerSlot) -> bool {
        !fought(self.toy.now.0 + 1) || self.fighters.contains(&slot.index())
    }
}

fn fought(tick: u32) -> bool {
    FIGHT.contains(&tick) || AGAIN.contains(&tick)
}

struct Seat {
    session: Session,
    world: World,
    hashes: Vec<(Tick, u64)>,
    held_for: Vec<(Tick, Vec<PlayerSlot>)>,
    inbox: VecDeque<(u32, TickPacket)>,
    errors: Vec<SessionError>,
}

struct Star {
    seats: Vec<Seat>,
    round: u32,
    /// Rounds a packet to or from the last seat takes.
    far: u32,
}

impl Star {
    fn new(fighters: [u8; 2]) -> Star {
        let slots: Vec<PlayerSlot> = (0..3).map(PlayerSlot::new).collect();
        let config = Config { watch_lag: LAG, lead_slack: 16, ..Config::battle() };
        let seat = |&s: &PlayerSlot| {
            let world = World { toy: ToySim::new(0x475, 6), fighters, orders: Vec::new() };
            let session = Session::new(config.clone(), s, &slots, 0x475, &world);
            Seat { session, world, hashes: Vec::new(), held_for: Vec::new(), inbox: VecDeque::new(), errors: Vec::new() }
        };
        Star { seats: slots.iter().map(seat).collect(), round: 0, far: 0 }
    }

    fn post(&mut self, from: usize, packet: TickPacket) {
        let to: Vec<usize> = if from == HOST { vec![1, 2] } else { vec![HOST] };
        for j in to {
            let trip = if from.max(j) == WATCHER { self.far } else { 0 };
            self.seats[j].inbox.push_back((self.round + trip, packet.clone()));
        }
    }

    /// One pass of the seats in `up`: a tick for the host, two at most for the others, as `Live::pump`.
    fn round(&mut self, up: &[usize]) {
        for &i in up {
            for _ in 0..if i == HOST { 1 } else { 2 } {
                while let Some(p) = self.seats[i].session.next_packet() {
                    self.post(i, p);
                }
                while self.seats[i].inbox.front().is_some_and(|m| m.0 <= self.round) {
                    let (_, p) = self.seats[i].inbox.pop_front().unwrap();
                    match self.seats[i].session.receive(p.clone()) {
                        Ok(()) if i == HOST => {
                            let other = 3 - p.from.index() as usize;
                            let trip = if other == WATCHER { self.far } else { 0 };
                            self.seats[other].inbox.push_back((self.round + trip, p));
                        }
                        Ok(()) => {}
                        Err(e) => self.seats[i].errors.push(e),
                    }
                }
                let s = &mut self.seats[i];
                match s.session.advance(&mut s.world) {
                    Advance::Stepped { tick, hash } => s.hashes.push((tick, hash)),
                    Advance::Waiting { tick, missing } => s.held_for.push((tick, missing)),
                    other => panic!("{other:?}"),
                }
            }
        }
        self.round += 1;
    }

    fn rounds(&mut self, n: u32, up: &[usize]) {
        (0..n).for_each(|_| self.round(up));
    }

    fn tick(&self, i: usize) -> u32 {
        self.seats[i].session.tick().0
    }

    /// Every seat ran the same ticks with the same orders.
    fn agree(&self) {
        let n = self.seats.iter().map(|s| s.hashes.len()).min().unwrap();
        for s in &self.seats {
            assert!(s.errors.is_empty(), "{:?}", s.errors);
            assert_eq!(s.hashes[..n], self.seats[0].hashes[..n]);
            assert_eq!(s.session.divergences(), 0);
        }
    }
}

const ALL: &[usize] = &[0, 1, 2];

/// Ablations: the `is_excused` filter in `Session::advance`; `self.late(packet)` in `receive`; the `behind`
/// term in `slack` (the watcher refuses what it missed); `is_excused` in `ready`.
#[test]
fn a_seat_that_stops_during_others_fight_holds_neither_fighter_and_catches_up() {
    let mut t = Star::new([0, 1]);
    t.rounds(40, ALL);
    let (was, held) = (t.tick(HOST), t.seats[1].held_for.len());
    t.rounds(LAG, &[0, 1]);
    assert_eq!(t.tick(HOST), was + LAG, "the fight runs at full speed");
    assert!(t.seats[1].held_for.len() <= held + LAG as usize, "a fighter's second pass alone waits");
    assert!(t.tick(WATCHER) < was + 3);
    t.round(&[2]);
    let behind = &t.seats[WATCHER].session;
    assert!(behind.ready() > LAG / 2, "what it holds can run: {}", behind.ready());
    t.rounds(LAG + 20, ALL);
    assert!(t.tick(HOST) <= t.tick(WATCHER) + 3, "{} against {}", t.tick(WATCHER), t.tick(HOST));
    t.rounds(150, ALL);
    assert!(t.tick(HOST) > FIGHT.end, "and the game goes on after the fight");
    t.agree();
}

/// The edges of two fights. Ablations: the `is_excused` arm of `advance`'s packet loop (a packet in hand counts
/// on one seat and not on another); `splice` in `pass_over` (the order is lost); `returned = 0` (the second fight's go in the wrong place); `!self.is_excused(self.local)` in `next_packet`.
#[test]
fn a_watchers_orders_wait_for_the_end_and_land_once_on_the_same_tick() {
    for far in [0, 3, 9] {
        let mut t = Star::new([0, 1]);
        t.far = far;
        for i in 0..3 {
            t.seats[i].session.set_input_delay(2 + far);
        }
        let mut given = Vec::new();
        while t.tick(WATCHER) < AGAIN.end + 60 {
            for i in 0..3 {
                let n = t.round * 3 + i as u32;
                if t.round % 5 == i as u32 && t.tick(WATCHER) < AGAIN.end {
                    t.seats[i].session.issue(Order::Attack { unit: n }.payload());
                    given.push((i as u8, n));
                }
            }
            t.round(ALL);
            assert!(t.round < 4_000, "stuck at {}", t.tick(WATCHER));
        }
        t.agree();
        let ran = &t.seats[HOST].world.orders;
        for slot in 0..3 {
            let got: Vec<u32> = ran.iter().filter(|o| o.1 == slot).map(|o| o.2).collect();
            let want: Vec<u32> = given.iter().filter(|g| g.0 == slot).map(|g| g.1).collect();
            assert_eq!(got, want, "seat {slot}, each once and in order, {far} rounds away");
        }
        assert!(ran.iter().filter(|o| o.1 == 2).all(|o| !fought(o.0)), "none of the watcher's in a fight");
        assert!(ran.iter().any(|o| o.1 == 1 && FIGHT.contains(&o.0)), "the fighter's are");
    }
}

/// A seat behind when the fight ends is waited for, and never further behind than `watch_lag`.
/// Ablations: `too_far_behind` in `advance`; `!self.absent.contains` in it.
#[test]
fn the_wait_at_the_end_is_bounded_and_a_dropped_seat_is_not_waited_for() {
    let mut t = Star::new([0, 1]);
    t.rounds(40, ALL);
    let was = t.tick(WATCHER);
    t.rounds(3 * LAG, &[0, 1]);
    let stop = t.tick(HOST);
    assert!((was + LAG..was + LAG + 6).contains(&stop), "the host stopped at {stop}, the watcher at {was}");
    assert_eq!(t.seats[HOST].held_for.last().unwrap().1, [PlayerSlot::new(2)], "and says for whom");
    let mut rounds = 0;
    while t.tick(WATCHER) + 3 < t.tick(HOST) {
        t.round(ALL);
        rounds += 1;
    }
    assert!(rounds <= LAG + 10, "level again after {rounds} rounds");
    t.agree();
    t.seats[HOST].session.dropped(PlayerSlot::new(2));
    t.rounds(3 * LAG, &[0, 1]);
    assert_eq!(t.tick(HOST), FIGHT.end, "the fight goes on without it, the game after it does not");
}

/// Every packet of this watcher comes late; its hashes are compared all the same. Ablation: `self.hear` in `late`.
#[test]
fn a_mismatch_in_a_watchers_copy_is_still_noticed() {
    let mut t = Star::new([0, 1]);
    t.far = 9;
    t.rounds(150, ALL);
    assert!((FIGHT.start + 10..FIGHT.end - 60).contains(&t.tick(HOST)), "{}", t.tick(HOST));
    t.seats[WATCHER].world.toy.bias = 1;
    t.seats[HOST].session.issue(Order::Attack { unit: 3 }.payload());
    t.rounds(15, ALL);
    assert_eq!(t.seats[HOST].session.divergences(), 0);
    t.rounds(20, ALL);
    let d = t.seats[HOST].session.divergence().expect("noticed");
    assert_eq!(d.peer, PlayerSlot::new(2));
    assert!(t.tick(HOST) < FIGHT.end, "while the fight still runs");
}

/// Ablation: `slot != self.authority` in `is_excused`.
#[test]
fn a_host_that_does_not_fight_is_waited_for_and_its_orders_run() {
    let mut t = Star::new([1, 2]);
    t.rounds(40, ALL);
    t.seats[HOST].session.issue(Order::Attack { unit: 77 }.payload());
    t.rounds(10, ALL);
    let ran = t.seats[1].world.orders.iter().find(|o| o.2 == 77).expect("the host's order");
    assert!(FIGHT.contains(&ran.0));
    let was = t.tick(1);
    t.rounds(20, &[1, 2]);
    assert!(t.tick(1) <= was + 3);
    t.agree();
}

/// A packet sent twice is still refused. Ablation: `packet.tick.0 < t` in `late`.
#[test]
fn a_late_packet_counts_once() {
    let mut t = Star::new([0, 1]);
    t.rounds(40, ALL);
    t.rounds(10, &[0, 1]);
    t.round(&[2]);
    let (_, p) = t.seats[HOST].inbox.iter().find(|m| m.1.from.index() == 2).cloned().expect("a late packet");
    let s = &mut t.seats[HOST].session;
    assert!(s.receive(p.clone()).is_ok());
    assert_eq!(s.receive(p.clone()), Err(SessionError::AlreadySimulated { tick: p.tick }));
}

/// Four seats or more: one comes back while another's late packets are still relayed. Ablation: `s.owed` in `Session::rejoin`.
#[test]
fn a_seat_that_comes_back_takes_another_watchers_late_packets() {
    let mut t = Star::new([0, 1]);
    t.rounds(40, ALL);
    t.rounds(10, &[0, 1]);
    t.round(&[2]);
    let (_, p) = t.seats[HOST].inbox.iter().find(|m| m.1.from.index() == 2).cloned().expect("a late packet");
    let host = &t.seats[HOST].session;
    let r = Rejoin {
        slot: PlayerSlot::new(1),
        authority: host.authority(),
        slots: host.slots().to_vec(),
        retired: Vec::new(),
        seed: host.seed(),
        next: host.tick(),
        hash: l2_net::state_hash(&t.seats[HOST].world),
        roster: Roster::default(),
        state: Vec::new(),
        delay: 2,
    };
    assert!(p.tick < r.next);
    let mut back = Session::rejoin(Config::battle(), &r, &t.seats[HOST].world);
    assert_eq!(back.receive(p), Ok(()));
}

/// Ablation: `is_retired` in `Session::lagging`.
#[test]
fn a_seat_that_has_gone_is_not_one_the_host_waits_for() {
    let mut t = Star::new([0, 1]);
    t.rounds(40, ALL);
    t.rounds(LAG, &[0, 1]);
    let (gone, s) = (PlayerSlot::new(2), &mut t.seats[1].session);
    assert_eq!(s.lagging(), [gone]);
    s.retire(gone, s.tick());
    assert_eq!(s.lagging(), []);
}
