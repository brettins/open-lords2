//! `[D]` #26 (one-way delay between seats), #366: virtual time. The wire moves bytes only when
//! the test thread steps it, 16 ms per pass.

use crate::kit::{self, Seat};
use l2_game::game::Assets;
use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};

const FRAME_MS: u64 = l2_game::TICK_MS as u64;

struct Half {
    from: TcpStream,
    to: TcpStream,
    held: VecDeque<(u64, Vec<u8>)>,
    out: Vec<u8>,
    eof: bool,
}

impl Half {
    fn new(from: TcpStream, to: TcpStream) -> Half {
        Half { from, to, held: VecDeque::new(), out: Vec::new(), eof: false }
    }

    fn step(&mut self, now: u64, one_way: u64, jitter: u64, seed: &mut u64) {
        let mut buf = [0u8; 65536];
        while !self.eof {
            match self.from.read(&mut buf) {
                Ok(0) => self.eof = true,
                Ok(n) => {
                    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    let extra = if jitter == 0 { 0 } else { (*seed >> 33) % 2 * jitter };
                    let behind = self.held.back().map_or(0, |(at, _)| *at);
                    self.held.push_back(((now + one_way + extra).max(behind), buf[..n].to_vec()));
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(_) => self.eof = true,
            }
        }
        while self.held.front().is_some_and(|(at, _)| *at <= now) {
            self.out.extend(self.held.pop_front().expect("a held chunk").1);
        }
        while !self.out.is_empty() {
            match self.to.write(&self.out) {
                Ok(n) => drop(self.out.drain(..n)),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(_) => {
                    self.out.clear();
                    self.held.clear();
                    self.eof = true;
                }
            }
        }
        if self.eof && self.held.is_empty() && self.out.is_empty() {
            let _ = self.to.shutdown(Shutdown::Write);
        }
    }
}

pub struct Wire {
    listener: TcpListener,
    target: u16,
    halves: Vec<Half>,
    now: u64,
    one_way: u64,
    far: Option<u64>,
    jitter: u64,
    seed: u64,
}

impl Wire {
    fn new(target: u16) -> Wire {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        listener.set_nonblocking(true).expect("nonblocking");
        Wire { listener, target, halves: Vec::new(), now: 0, one_way: 0, far: None, jitter: 0, seed: 0x2545_F491_4F6C_DD1D }
    }

    pub fn port(&self) -> u16 {
        self.listener.local_addr().expect("bound").port()
    }

    pub fn step(&mut self) {
        while let Ok((c, _)) = self.listener.accept() {
            let s = TcpStream::connect(("127.0.0.1", self.target)).expect("the host");
            for t in [&c, &s] {
                let _ = (t.set_nodelay(true), t.set_nonblocking(true));
            }
            self.halves.push(Half::new(c.try_clone().expect("a clone"), s.try_clone().expect("a clone")));
            self.halves.push(Half::new(s, c));
        }
        for (i, h) in self.halves.iter_mut().enumerate() {
            // Two halves a connection; the second joiner's is the far one.
            let one_way = if i / 2 == 1 { self.far.unwrap_or(self.one_way) } else { self.one_way };
            h.step(self.now, one_way, self.jitter, &mut self.seed);
        }
    }

    fn frame(&mut self) {
        self.now += FRAME_MS;
    }
}

impl Slow {
    /// `[D]` each chunk is held a further `ms` on a fixed-seed coin flip, still in order.
    pub fn jitter(&mut self, ms: u64) {
        self.wire.jitter = ms;
    }

    pub fn port(&self) -> u16 {
        self.wire.port()
    }

    /// One frame of every seat, `step` in place of `play`; false leaves that seat's program stopped.
    pub fn frame(&mut self, assets: &Assets, step: &mut dyn FnMut(usize, &mut Seat) -> bool) {
        for (i, s) in self.seats.iter_mut().enumerate() {
            if step(i, s) {
                s.pump(assets);
            }
            self.wire.step();
        }
        self.wire.frame();
    }
}

pub struct Slow {
    pub seats: Vec<Seat>,
    wire: Wire,
}

/// `[D]` the lobby runs at no delay; `one_way_ms` applies after the start.
pub fn game(assets: &Assets, n: u8, one_way_ms: u64) -> Slow {
    let (host, port) = kit::host(assets);
    let mut wire = Wire::new(port);
    let names = ["Matilda", "John", "Geoffrey"];
    let mut seats = vec![host];
    seats.extend((1..n).map(|i| Seat::joiner(names[i as usize - 1], i, wire.port())));
    kit::start_with(&mut seats, assets, n as usize, &mut || wire.step());
    wire.one_way = one_way_ms;
    Slow { seats, wire }
}

#[derive(Debug, Default)]
pub struct Run {
    pub frames: u32,
    pub ran: Vec<u32>,
    pub idle: Vec<u32>,
    pub uneven: Vec<u32>,
}

impl Run {
    pub fn speed(&self, seat: usize) -> f64 {
        self.ran[seat] as f64 / self.frames as f64
    }
}

/// `[D]` a late pass is not made up, unlike `Ticker`: the speed is ticks per pump.
pub fn frames(slow: &mut Slow, assets: &Assets, frames: u32) -> Run {
    let n = slow.seats.len();
    let mut run = Run { frames, ran: vec![0; n], idle: vec![0; n], uneven: vec![0; n] };
    for _ in 0..frames {
        for (i, s) in slow.seats.iter_mut().enumerate() {
            let before = s.tick();
            s.play();
            s.pump(assets);
            slow.wire.step();
            let ran = s.tick() - before;
            run.ran[i] += ran;
            run.idle[i] += (ran == 0) as u32;
            run.uneven[i] += (ran != 1) as u32;
        }
        slow.wire.frame();
    }
    run
}

pub fn delay(seat: &Seat) -> u32 {
    seat.live().session.config().input_delay
}

/// C475: every link `one_way_ms` from here on, the third seat's `far_ms`.
pub fn set(slow: &mut Slow, one_way_ms: u64, far_ms: u64) {
    slow.wire.one_way = one_way_ms;
    slow.wire.far = Some(far_ms);
}
