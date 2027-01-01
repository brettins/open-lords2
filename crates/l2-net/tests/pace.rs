//! `[D]` #26 on scripted pump schedules, not wall time: `relay_play`'s 10 s deadline failed 3 of 12 loaded runs.

use l2_net::lockstep::{CALM, DEBT, FORGET, HITCH, LOWER_AT, PERIOD};
use l2_net::{Pace, MAX_DELAY, MIN_DELAY};

fn pump(p: &mut Pace, have: u32) -> (u32, Option<u32>) {
    let budget = p.owe().min(l2_net::CATCH_UP);
    let ran = budget.min(have);
    for _ in 0..ran {
        p.stepped();
    }
    p.pumped(ran);
    (ran, p.judge())
}

#[test]
fn a_pump_runs_one_tick_however_many_are_in_hand() {
    let mut p = Pace::default();
    let ran: u32 = (0..1000).map(|_| pump(&mut p, 50).0).sum();
    assert_eq!(ran, 1000);
}

/// Ablation: `.min(DEBT)` in `Pace::owe` (the stall's two seconds are replayed at 2×).
#[test]
fn after_a_stall_the_clock_carries_on_rather_than_fast_forwarding() {
    let mut p = Pace::default();
    for _ in 0..125 {
        pump(&mut p, 0);
    }
    let after: u32 = (0..60).map(|_| pump(&mut p, 50).0).sum();
    assert!(after <= 60 + DEBT, "{after} ticks in 60 pumps after a 2 s stall");
    assert!(after >= 60, "and the debt it may keep is repaid");
}

/// Ablation: the `self.late` line in `Pace::pumped`.
#[test]
fn a_packet_late_by_a_pump_raises_the_delay_at_the_period_end() {
    let mut p = Pace::default();
    let mut changed = None;
    for i in 0..PERIOD {
        changed = pump(&mut p, if i == 3 { 0 } else { 1 }).1.or(changed);
    }
    assert_eq!(changed, Some(MIN_DELAY + 1));
}

/// Ablation: the `1..=HITCH` range in `Pace::pumped` (a dropped seat raises it to the clamp).
#[test]
fn a_stall_past_a_hitch_is_a_drop_not_latency() {
    let mut p = Pace::default();
    for _ in 0..HITCH + 1 {
        pump(&mut p, 0);
    }
    for _ in 0..PERIOD * 4 {
        pump(&mut p, 1);
    }
    assert_eq!(p.delay(), MIN_DELAY);
}

#[test]
fn a_long_run_of_late_packets_stops_at_the_clamp() {
    let mut p = Pace::default();
    for i in 0..PERIOD * 40 {
        pump(&mut p, i % 2);
    }
    assert_eq!(p.delay(), MAX_DELAY);
}

/// Ablation: `self.calm >= CALM` in `Pace::judge` (a step down every period).
#[test]
fn the_delay_comes_down_one_step_after_calm_periods() {
    let mut p = Pace::new(8);
    for period in 1..=CALM {
        for _ in 0..PERIOD {
            p.arrived(100 + LOWER_AT, 100);
            pump(&mut p, 1);
        }
        let want = if period < CALM { 8 } else { 7 };
        assert_eq!(p.delay(), want, "after period {period}");
    }
}

#[test]
fn a_thin_margin_holds_the_delay() {
    let mut p = Pace::new(8);
    for _ in 0..PERIOD * CALM * 3 {
        p.arrived(100 + LOWER_AT - 1, 100);
        pump(&mut p, 1);
    }
    assert_eq!(p.delay(), 8);
}

fn calm(p: &mut Pace, periods: u32) {
    for _ in 0..PERIOD * periods {
        p.arrived(100 + LOWER_AT, 100);
        pump(p, 1);
    }
}

fn late(p: &mut Pace) {
    for i in 0..PERIOD {
        pump(p, if i == 3 { 0 } else { 1 });
    }
}

/// Ablation: `self.delay > self.floor` in `Pace::judge` (it steps back down to the
/// delay that stalled, and stalls again every 15 s).
#[test]
fn a_delay_that_stalled_is_not_stepped_down_to_for_a_minute() {
    let mut p = Pace::new(6);
    calm(&mut p, CALM);
    assert_eq!(p.delay(), 5);
    late(&mut p);
    assert_eq!(p.delay(), 6);
    calm(&mut p, CALM * 3);
    assert_eq!(p.delay(), 6, "5 stalled; it waits out FORGET");
    calm(&mut p, FORGET);
    assert!(p.delay() < 6, "and then tries again");
}

/// Ablation: `if self.lowered` in `Pace::judge` (the start's stall holds the delay up a minute).
#[test]
fn a_raise_not_after_a_step_down_sets_no_floor() {
    let mut p = Pace::new(5);
    late(&mut p);
    assert_eq!(p.delay(), 6);
    calm(&mut p, CALM);
    assert_eq!(p.delay(), 5);
}

/// C475: 250 ms at a time, `margin` ticks ahead for the seats still waited for.
fn period(p: &mut Pace, margin: impl Fn(u32) -> u32) -> Option<u32> {
    (0..PERIOD).filter_map(|_| {
        p.arrived(100 + margin(p.delay()), 100);
        pump(p, 1).1
    }).last()
}

/// Ablations: the `rush` arm in `Pace::judge` (five seconds a step); `self.rush = false` in it (it falls through the
/// fighters' own need); `Pace::resume`'s `before.delay > self.delay`.
#[test]
fn a_battle_finds_the_fighters_delay_at_once_and_the_campaigns_comes_back() {
    let mut p = Pace::new(18);
    let need = 6;
    let margin = |d: u32| LOWER_AT + 2 * d.saturating_sub(need);
    let before = p.fight(false);
    period(&mut p, |d| margin(d) + 1);
    assert_eq!(p.delay(), need - 1, "one period, by what was spare");
    period(&mut p, |_| LOWER_AT - 1);
    (0..5).for_each(|_| drop(period(&mut p, |_| LOWER_AT + 4)));
    assert_eq!(p.delay(), need - 1, "then slowly again");
    p.resume(before);
    assert_eq!(p.delay(), 18);
    let mut up = Pace::new(4);
    let before = up.fight(false);
    (0..4 * PERIOD).for_each(|i| drop(pump(&mut up, (i % 3 != 0) as u32)));
    let worse = up.delay();
    assert!(worse > 4);
    up.resume(before);
    assert_eq!(up.delay(), worse, "a fighter's link that worsened is not forgotten");
}

/// Ablation: `if alone { MIN_DELAY }` in `Pace::fight`: no packet says how much is spare.
#[test]
fn a_host_that_fights_the_computer_waits_for_nobody() {
    let mut p = Pace::new(18);
    p.fight(true);
    assert_eq!(p.delay(), MIN_DELAY);
}
