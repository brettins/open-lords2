//! `[D]` #26: joiners reach the host through a proxy that adds one-way delay; seats are
//! pumped once per 16 ms of wall time, as `events.rs` pumps them.

use crate::kit::{self, Seat};
use l2_game::game::Assets;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::time::{Duration, Instant};

fn pipe(mut from: TcpStream, mut to: TcpStream, delay: Duration) {
    let (tx, rx) = mpsc::channel::<(Instant, Vec<u8>)>();
    std::thread::spawn(move || {
        let mut buf = [0u8; 65536];
        while let Ok(n @ 1..) = from.read(&mut buf) {
            if tx.send((Instant::now() + delay, buf[..n].to_vec())).is_err() {
                break;
            }
        }
    });
    std::thread::spawn(move || {
        while let Ok((at, bytes)) = rx.recv() {
            std::thread::sleep(at.saturating_duration_since(Instant::now()));
            if to.write_all(&bytes).is_err() {
                break;
            }
        }
    });
}

pub fn proxy(target: u16, one_way: Duration) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = l.local_addr().expect("bound").port();
    std::thread::spawn(move || {
        for c in l.incoming() {
            let Ok(c) = c else { break };
            let Ok(s) = TcpStream::connect(("127.0.0.1", target)) else { break };
            let _ = (c.set_nodelay(true), s.set_nodelay(true));
            pipe(c.try_clone().unwrap(), s.try_clone().unwrap(), one_way);
            pipe(s, c, one_way);
        }
    });
    port
}

pub fn game(assets: &Assets, n: u8, one_way_ms: u64) -> Vec<Seat> {
    let (host, port) = kit::host(assets);
    let via = proxy(port, Duration::from_millis(one_way_ms));
    let names = ["Matilda", "John", "Geoffrey"];
    let mut seats = vec![host];
    seats.extend((1..n).map(|i| Seat::joiner(names[i as usize - 1], i, via)));
    kit::start(&mut seats, assets, n as usize);
    seats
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
pub fn frames(seats: &mut [Seat], assets: &Assets, frames: u32) -> Run {
    let n = seats.len();
    let mut run = Run { frames, ran: vec![0; n], idle: vec![0; n], uneven: vec![0; n] };
    let mut next = Instant::now();
    for _ in 0..frames {
        for (i, s) in seats.iter_mut().enumerate() {
            let before = s.tick();
            s.play();
            s.pump(assets);
            let ran = s.tick() - before;
            run.ran[i] += ran;
            run.idle[i] += (ran == 0) as u32;
            run.uneven[i] += (ran != 1) as u32;
        }
        next = (next + Duration::from_millis(16)).max(Instant::now());
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    run
}

pub fn delay(seat: &Seat) -> u32 {
    seat.live().session.config().input_delay
}
