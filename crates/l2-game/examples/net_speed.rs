//! `[V]` a measurement, #26: the session's speed over real TCP against one-way delay, as a table.
//! `L2_SPEED_MS=0,16,50 L2_SPEED_SEATS=2 cargo run --release -p l2-game --example net_speed`

#[allow(dead_code)]
#[path = "../tests/net_game/kit.rs"]
mod kit;
#[allow(dead_code)]
#[path = "../tests/net_game/loopback.rs"]
mod loopback;
#[allow(dead_code)]
#[path = "../tests/net_game/seats.rs"]
mod seats;
#[allow(dead_code)]
#[path = "../tests/net_game/slow_link.rs"]
mod slow_link;

use slow_link::delay;

fn env(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.into())
}

fn main() {
    kit::big_stack(table);
}

fn table() {
    let Some(assets) = seats::assets() else { l2_testkit::skip!("no install") };
    let n: u8 = env("L2_SPEED_SEATS", "2").parse().unwrap();
    let settle: u32 = env("L2_SPEED_SETTLE", "190").parse().unwrap();
    for ms in env("L2_SPEED_MS", "0,8,16,32,50,100,150").split(',').map(|s| s.parse::<u64>().unwrap()) {
        let _scope = kit::scope(&format!("speed{ms}"));
        let mut slow = slow_link::game(&assets, n, ms);
        slow_link::frames(&mut slow, &assets, settle);
        let r = slow_link::frames(&mut slow, &assets, env("L2_SPEED_FRAMES", "250").parse().unwrap());
        let speed: Vec<String> = (0..slow.seats.len()).map(|i| format!("{:.0}%", r.speed(i) * 100.0)).collect();
        println!(
            "seats {n} one-way {ms:>3} ms: speed {speed:?} idle {:?} uneven {:?} delay {}",
            r.idle,
            r.uneven,
            delay(&slow.seats[0])
        );
    }
}
