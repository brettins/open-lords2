//! `[V]` #26 over real TCP on 127.0.0.1.

use crate::kit::{self, Seat};
use crate::seats::assets;
use crate::slow_link::{self, delay};
use l2_game::game::Assets;
use l2_net::lockstep::DEBT;
use std::time::Duration;

/// `[D]` ticks per pump, no wall-clock claim: `relay_play`'s 10 s deadline failed 3 of 12 loaded runs.
fn passes(seats: &mut [Seat], assets: &Assets, n: u32, who: usize) -> u32 {
    let mut uneven = 0;
    for _ in 0..n {
        for (i, s) in seats.iter_mut().take(who).enumerate() {
            let before = s.tick();
            s.play();
            s.pump(assets);
            uneven += (i == 1 && s.tick() != before + 1) as u32;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    uneven
}

/// Ablation: `self.pace.owe().min(CATCH_UP)` in `Live::pump` (the host runs
/// `CATCH_UP` a pump); `.min(DEBT)` in `Pace::owe` (the stall is replayed at 2×);
/// a joiner's `CATCH_UP` budget as 1 (the joiner stays behind).
#[test]
fn the_host_runs_a_tick_a_pump_and_a_stall_is_not_replayed() {
    kit::big_stack(host_clock);
}

fn host_clock() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("pacing");
    let (host, port) = kit::host(&assets);
    let mut seats = vec![host, Seat::joiner("Matilda", 1, port)];
    kit::start(&mut seats, &assets, 2);
    passes(&mut seats, &assets, 60, 2);

    let h0 = seats[0].tick();
    let uneven = passes(&mut seats, &assets, 300, 2);
    let ran = seats[0].tick() - h0;
    assert!(uneven <= 30, "the joiner stepped other than once in {uneven} of 300 pumps");
    assert!(ran <= 300 + DEBT, "the host ran {ran} ticks in 300 pumps");
    assert!(ran >= 150, "the game stalled: {ran} ticks in 300 pumps");

    passes(&mut seats, &assets, 120, 1);
    let lead = delay(&seats[0]) + 1;
    assert!(seats[0].tick() <= seats[1].tick() + lead, "the host waited for its joiner");
    let h1 = seats[0].tick();
    passes(&mut seats, &assets, 60, 2);
    let after = seats[0].tick() - h1;
    assert!(after <= 60 + DEBT, "{after} ticks in the 60 pumps after a 120-pump stall");
    assert!(seats[1].tick() >= seats[0].tick(), "the joiner caught up: {} behind {}", seats[1].tick(), seats[0].tick());
    assert_eq!(seats[0].hash_at(kit::common_tick(&seats)), seats[1].hash_at(kit::common_tick(&seats)));
}

fn settled(n: u8, one_way_ms: u64) -> (f64, u32, Vec<u32>) {
    let assets = assets().expect("an install");
    let _scope = kit::scope(&format!("slow{n}-{one_way_ms}"));
    let mut slow = slow_link::game(&assets, n, one_way_ms);
    slow_link::frames(&mut slow, &assets, 250);
    let r = slow_link::frames(&mut slow, &assets, 125);
    let seats = &slow.seats;
    let delays = seats.iter().map(delay).collect();
    let t = kit::common_tick(seats);
    assert!(seats[0].hash_at(t).is_some() && seats.iter().all(|s| s.hash_at(t) == seats[0].hash_at(t)), "the worlds agree at {t:?}");
    (r.speed(0), delay(&seats[0]), delays)
}

/// Ablation: `self.send_all(&Message::Delay(..))` and `set_input_delay` in
/// `Live::judge` (43 % at 100 ms, the table in `docs/netcode.md` §4); the
/// `Message::Delay` arm in `Live::from_host` (the joiner stays on 2).
/// `[D]` 100 % measured, bound 95 % (#366).
#[test]
fn over_a_100_ms_link_the_delay_rises_until_the_game_runs_in_real_time() {
    if assets().is_none() {
        l2_testkit::skip!("no install");
    }
    let (speed, d, delays) = std::thread::Builder::new()
        .stack_size(32 << 20)
        .spawn(|| settled(2, 100))
        .unwrap()
        .join()
        .unwrap();
    assert!(speed >= 0.95, "{:.0} % of real time on delay {d}", speed * 100.0);
    assert!(d >= 7, "delay {d}");
    assert!(delays.iter().all(|&x| x == d), "every seat on the host's delay: {delays:?}");
}

/// Joiner to joiner is two hops through the host (C260's star).
/// `[D]` 100 % measured, bound 95 % (#366).
#[test]
fn four_seats_on_a_50_ms_star_run_in_real_time() {
    if assets().is_none() {
        l2_testkit::skip!("no install");
    }
    let (speed, d, delays) = std::thread::Builder::new()
        .stack_size(32 << 20)
        .spawn(|| settled(4, 50))
        .unwrap()
        .join()
        .unwrap();
    assert!(speed >= 0.95, "{:.0} % of real time on delay {d}", speed * 100.0);
    assert!(delays.iter().all(|&x| x == d), "every seat on the host's delay: {delays:?}");
}

/// Ablation: the `ready() <= KEEP` break in `Live::pump` (half the joiner's frames step
/// 0 then 2; 64 of 125 measured).
/// `[D]` the link holds each packet a further frame on a coin flip; 0 uneven measured, 3 allowed (#366).
#[test]
fn on_a_lan_a_joiner_steps_once_a_frame() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("even");
        let mut slow = slow_link::game(&assets, 2, 0);
        slow.jitter(l2_game::TICK_MS as u64);
        slow_link::frames(&mut slow, &assets, 60);
        let r = slow_link::frames(&mut slow, &assets, 125);
        assert!(r.uneven[1] <= 3, "the joiner stepped other than once in {} of 125 frames", r.uneven[1]);
    });
}
