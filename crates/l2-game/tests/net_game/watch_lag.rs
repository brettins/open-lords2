//! C475: two seats of three fight a real battle and the third is slow, over TCP through `slow_link`'s virtual time.

use crate::kit::{self, Seat};
use crate::open_boxes::army;
use crate::seats::assets;
use crate::slow_link::{self, delay, Slow};
use l2_game::battlefield::BattleOp;
use l2_game::command as cmd;
use l2_game::game::Assets;
use l2_game::net::{QUIET, TIMEOUT};
use l2_game::screen::Ctx;
use l2_game::screens::leave::LeaveScreen;
use l2_game::{turn, Game};
use l2_net::Tick;

/// Alike on every world: an army of realm `r` and one of the next beside its town.
fn armies(g: &mut Game, r: u8) -> (usize, usize) {
    g.kingdom.options.fight_humans_only_byte = 1;
    let k = &g.kingdom;
    let c = k.county_ids().find(|&c| k.counties[c].owner == r).expect("a county");
    let (x, y) = (g.anchor_x[c], g.anchor_y[c]);
    (army(g, r, (x, y), 400), army(g, r + 1, (x + 1, y), 400))
}

fn on_field(s: &Slow) -> usize {
    s.seats.iter().filter(|s| s.game.battle.is_some()).count()
}

/// Seats 0 and 1 on the field against each other, seat 2 (realm 3) not in it.
fn fight(assets: &Assets, one_way_ms: u64, far_ms: u64) -> Slow {
    fight_after(assets, one_way_ms, far_ms, 60)
}

fn fight_after(assets: &Assets, one_way_ms: u64, far_ms: u64, settle: u32) -> Slow {
    fight_of(assets, (3, 0), (one_way_ms, far_ms), settle)
}

/// `n` seats, `first` and the next of them fighting. The links are slow for `settle` frames of the campaign first.
fn fight_of(assets: &Assets, (n, first): (u8, usize), (one_way_ms, far_ms): (u64, u64), settle: u32) -> Slow {
    let mut t = slow_link::game(assets, n, 0);
    // Seated in the order they connected, which is the wire's.
    t.seats.sort_by_key(|s| s.game.net.me);
    while t.seats.iter().any(|s| s.tick() != t.seats[0].tick()) || t.seats[0].tick() < 5 {
        let least = t.seats.iter().map(|s| s.tick()).min().unwrap();
        t.frame(assets, &mut |_, s| s.tick() == least || s.tick() < 5);
    }
    let all: Vec<_> = t.seats.iter_mut().map(|s| armies(&mut s.game, first as u8 + 1)).collect();
    assert!(all.iter().all(|a| *a == all[0]));
    let (unit, foe) = all[0];
    // The town's own tiles push both armies off first.
    slow_link::set(&mut t, one_way_ms, far_ms);
    frames(&mut t, assets, settle);
    let g = &mut t.seats[first].game;
    let dest = g.kingdom.campaign.units.get(foe).map(|u| (u.x, u.y)).expect("the other army");
    g.issue(cmd::MoveUnit { unit, dest, merge: 0 });
    let mut asked = vec![false; n as usize];
    for _ in 0..2_000 {
        t.frame(assets, &mut |i, s| {
            if (first..first + 2).contains(&i) && !asked[i] && turn::pending_question(&s.game).is_some() {
                asked[i] = true;
                s.game.issue(cmd::TakeTheField {});
            }
            true
        });
        if on_field(&t) == n as usize {
            break;
        }
    }
    assert_eq!(on_field(&t), n as usize, "the battle began");
    t
}

/// Ticks each seat ran over `frames`, the third seat stopped when `stopped(frame)`.
fn run(t: &mut Slow, assets: &Assets, frames: u32, stopped: impl Fn(u32) -> bool) -> [f64; 3] {
    let was: Vec<u32> = t.seats.iter().map(|s| s.tick()).collect();
    for f in 0..frames {
        t.frame(assets, &mut |i, _| i != 2 || !stopped(f));
    }
    assert_eq!(on_field(t), 3, "still fighting");
    [0, 1, 2].map(|i| (t.seats[i].tick() - was[i]) as f64 / frames as f64)
}

fn agree(t: &Slow) {
    let at = Tick(t.seats.iter().map(|s| s.tick()).min().unwrap() - 2);
    let h: Vec<_> = t.seats.iter().map(|s| s.hash_at(at)).collect();
    assert!(h[0].is_some() && h.iter().all(|x| *x == h[0]), "at {at:?}: {h:?}");
    assert!(t.seats.iter().all(|s| s.live().session.divergences() == 0));
}

/// The measurement C475 quotes. `cargo test -p l2-game --test net_game slow_third -- --ignored --nocapture`
#[test]
#[ignore = "a measurement: prints the table"]
fn a_slow_third_seat_in_a_real_battle() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    for (far, stop) in [(16, 0), (100, 0), (150, 0), (250, 0), (16, 12), (16, 60)] {
        let _scope = kit::scope(&format!("watch{far}-{stop}"));
        let mut t = fight(&assets, 16, far);
        run(&mut t, &assets, 600, |f| f % 250 < stop);
        let speed = run(&mut t, &assets, 1_000, |f| f % 250 < stop).map(|s| format!("{:.0}%", s * 100.0));
        let behind = t.seats[0].tick() as i64 - t.seats[2].tick() as i64;
        println!("third {far:>3} ms, stopped {stop:>2} of 250: speed {speed:?} delay {} behind {behind}", delay(&t.seats[0]));
        agree(&t);
    }
}

/// Ablations: `awaits` in `Stepper`; `is_excused` before `pace.arrived` in `Live` (the far seat's delay is everyone's);
/// `pace.fight` in `pace_battle`; `pace.resume` in it (137 frames still, measured).
#[test]
fn a_far_and_halting_third_seat_slows_neither_fighter_and_all_agree_after_the_battle() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("watch-end");
    let mut t = fight_after(&assets, 16, 250, 600);
    let campaign = delay(&t.seats[0]);
    assert!(campaign > 12, "everyone's delay before it: {campaign}");
    run(&mut t, &assets, 100, |_| false);
    let speed = run(&mut t, &assets, 250, |f| f < 60);
    assert!(speed[0] > 0.98 && speed[1] > 0.98, "{speed:?}");
    assert!(delay(&t.seats[0]) <= 4, "the fighters' own delay: {}", delay(&t.seats[0]));
    assert!(t.seats[..2].iter().all(|s| !s.game.net.stalled && s.game.net.quiet.is_empty()));
    agree(&t);
    // The third seat stops, and the battle ends while it is behind.
    t.seats[0].game.issue(cmd::BattleOrder { op: BattleOp::Autocalc });
    t.seats[1].game.issue(cmd::BattleOrder { op: BattleOp::Autocalc });
    for _ in 0..60 {
        t.frame(&assets, &mut |i, _| i != 2);
    }
    (0..2).for_each(|i| drop(t.seats[i].game.issue(cmd::FinishBattle {})));
    let mut still = 0;
    for _ in 0..400 {
        let was = t.seats[0].tick();
        t.frame(&assets, &mut |_, _| true);
        still += (t.seats[0].tick() == was) as u32;
    }
    assert_eq!(on_field(&t), 0);
    assert!(still < 80, "{still} frames still, for 60 missed and a delay that is known");
    assert!(t.seats.iter().all(|s| !s.game.net.stalled));
    agree(&t);
}

/// C388's box for a seat that does not fight comes when the battle is over. Ablations: `session.dropped` in `Live::away`
/// (the host stops ten seconds on); `held` in `Live::pump` (the box stands over a running battle);
/// the `awaits` arm of `LeaveScreen::lines`.
#[test]
fn a_dropped_third_seat_is_waited_for_after_the_battle() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("watch-drop");
    let mut t = fight(&assets, 0, 0);
    for (i, says) in [(1, "The battle will wait for you."), (2, "The game will wait for you.")] {
        let ctx = Ctx { game: &mut t.seats[i].game, assets: &assets };
        assert_eq!(LeaveScreen::lines(&ctx)[1], says);
    }
    drop(t.seats.pop());
    went_on(&mut t, &assets);
    for i in 0..2 {
        t.seats[i].game.issue(cmd::BattleOrder { op: BattleOp::Autocalc });
    }
    frames(&mut t, &assets, 20);
    (0..2).for_each(|i| drop(t.seats[i].game.issue(cmd::FinishBattle {})));
    frames(&mut t, &assets, 60);
    assert!(t.seats.iter().all(|s| s.game.battle.is_none() && s.game.net.waiting.len() == 1), "{:?}", t.seats[0].game.net.waiting);
    let at = t.seats[0].tick();
    frames(&mut t, &assets, 60);
    assert_eq!(t.seats[0].tick(), at, "the campaign stands still for it");
}

/// Ablation: `session.returned` in `Live::admit` (once back it is never waited for in a battle).
#[test]
fn a_third_seat_comes_back_into_the_running_battle() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("watch-back");
        let mut t = fight(&assets, 0, 0);
        let third = t.seats.pop().unwrap();
        let n = third.game.prefs.install.0[0] - 0xA0;
        drop(third);
        went_on(&mut t, &assets);
        let back = Seat::joiner("John", n, t.port());
        t.seats.push(back);
        for _ in 0..1_000 {
            frames(&mut t, &assets, 1);
            if t.seats[2].live.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let speed = run(&mut t, &assets, 300, |_| false);
        assert!(speed.iter().all(|&s| s > 0.95), "{speed:?}");
        agree(&t);
        let was = t.seats[0].tick();
        run(&mut t, &assets, l2_net::WATCH_LAG + 100, |_| true);
        let ran = t.seats[0].tick() - was;
        assert!(ran < l2_net::WATCH_LAG + 20, "waited for again past ten seconds: {ran}");
    });
}

/// The third program freezes with its connection open. Ablations: `waits` in `Live::silent` (the fighter's box names the host);
/// `pace_battle`'s `!battle` (the delay of the seat that has gone comes back).
#[test]
fn a_frozen_third_seat_is_named_to_both_fighters_and_given_to_the_computer() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("watch-frozen");
    let mut t = fight_after(&assets, 16, 250, 600);
    let third = kit::name_of(&t.seats[2]);
    let freeze = |t: &mut Slow, n| (0..n).for_each(|_| t.frame(&assets, &mut |i, _| i != 2));
    freeze(&mut t, l2_net::WATCH_LAG + QUIET + 60);
    for s in &t.seats[..2] {
        assert_eq!(s.game.net.quiet, [third.clone()]);
    }
    t.seats[0].game.net.computer_plays = true;
    let was = t.seats[0].tick();
    freeze(&mut t, 200);
    assert!(t.seats[0].tick() - was > 150, "the battle goes on");
    assert!(delay(&t.seats[0]) <= 5, "at the fighters' delay: {}", delay(&t.seats[0]));
}

/// The same for over a minute: the host lets its connection go. Ablation: a joiner's halt at `TIMEOUT` put back in `Live::silent`.
#[test]
fn a_third_seat_frozen_for_over_a_minute_stops_no_fighter() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("watch-minute");
    let mut t = fight(&assets, 16, 16);
    // The host loses a frame in a hundred, so its own minute ends after the other fighter's.
    for f in 0..l2_net::WATCH_LAG + TIMEOUT + 200 {
        t.frame(&assets, &mut |i, _| i != 2 && (i != 0 || f % 100 != 0));
    }
    assert!(t.seats[..2].iter().all(|s| !s.live().session.is_halted() && !s.game.net.stalled));
    let was = t.seats[1].tick();
    (0..100).for_each(|_| t.frame(&assets, &mut |i, _| i != 2));
    assert!(t.seats[1].tick() - was > 90);
}

/// Ablation: `self.held()` in `Live::control` (a realm no box names is given away for good).
#[test]
fn the_computer_takes_only_the_seat_the_box_names() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("watch-named");
    let mut t = fight(&assets, 0, 0);
    let fighter = kit::name_of(&t.seats[1]);
    for _ in 0..2 {
        drop(t.seats.pop());
        frames(&mut t, &assets, 40);
    }
    assert_eq!(t.seats[0].game.net.waiting, [fighter]);
    t.seats[0].game.net.computer_plays = true;
    frames(&mut t, &assets, 40);
    let human = |r: usize| t.seats[0].game.kingdom.realms[r].is_human;
    assert!(!human(2) && human(3), "{} {}", human(2), human(3));
}

/// A seat long gone is not the one a fighter waits for. Ablation: `missing == [host]` with `behind.retain` in
/// `Live::silent` (no box comes).
#[test]
fn a_fighter_who_freezes_is_named_though_a_watcher_went_before() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let _scope = kit::scope("watch-gone");
    let mut t = fight_of(&assets, (4, 1), (0, 0), 60);
    let fighter = kit::name_of(&t.seats[2]);
    drop(t.seats.pop());
    went_on(&mut t, &assets);
    for _ in 0..QUIET + 60 {
        t.frame(&assets, &mut |i, _| i != 2);
    }
    for s in &t.seats[..2] {
        assert_eq!(s.game.net.quiet, [fighter.clone()]);
    }
}

fn frames(t: &mut Slow, assets: &Assets, n: u32) {
    (0..n).for_each(|_| t.frame(assets, &mut |_, _| true));
}

/// The two fighters go on past `WATCH_LAG` with no box.
fn went_on(t: &mut Slow, assets: &Assets) {
    let was = t.seats[0].tick();
    frames(t, assets, l2_net::WATCH_LAG + 200);
    let ran = t.seats[0].tick() - was;
    assert!(ran > l2_net::WATCH_LAG + 150, "{ran} ticks");
    assert!(t.seats.iter().all(|s| s.game.net.waiting.is_empty()), "no box over the battle");
}
