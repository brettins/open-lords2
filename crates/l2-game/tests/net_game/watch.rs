//! C476: a seat that does not fight opens the battle and leaves it again, over TCP on 127.0.0.1.

use crate::open_boxes::{Seat, Table};
use crate::others_fight::{fight, picture};
use l2_game::battlefield::{BattleOp, Mode, OVERVIEW};
use l2_game::game::BattleControls as Scheme;
use l2_game::command as cmd;
use l2_game::game::Assets;
use l2_game::input::{Event, Key};
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::text::{PlayerName, NAME_MAX_TYPED};
use l2_game::net::continue_alone;
use l2_net::HaltReason;
use l2_view::Canvas;

fn send(s: &mut Seat, assets: &Assets, events: &[Event]) {
    for &e in events {
        s.screens.handle(e, &mut Ctx { game: &mut s.game, assets });
    }
}

fn button(s: &Seat) -> (i32, i32) {
    let (r, _) = s.screens.watch_button(&s.game, 640).expect("a button");
    (r.x + r.w - 5, r.y + r.h - 5)
}

fn press(s: &mut Seat, assets: &Assets) {
    let (x, y) = button(s);
    send(s, assets, &[Event::Pointer { x, y }, Event::Click { x, y }, Event::Release { x, y }]);
}

const FIELD: [ScreenId; 2] = [ScreenId::Campaign, ScreenId::Battlefield];

/// Points 8 apart over the whole frame, every mouse event and the field's keys. Ablations: `!looks` in `BattlefieldScreen::handle`;
/// `!watches` at `announce_modern` (Modern); the `DoubleClick` arm in `watch_press`; `open` in `on_watch`;
/// `b.owner = me` in `seat_battle` (Classic: the fighter's men are this seat's to order);
/// `others_fight` in `Machine::pointer`.
#[test]
fn a_seat_that_watches_gives_no_order_and_goes_back_by_the_same_corner() {
    for scheme in [Scheme::Classic, Scheme::Modern] {
        let Some(mut t) = fight(true) else { l2_testkit::skip!("no install") };
        let r = &t.seats[0].game.battle.as_ref().unwrap().runner;
        let men: Vec<usize> = (0..r.fighters.len()).filter(|&i| r.sim.figures[r.fighters[i].sim].owner == 1).collect();
        t.seats[0].game.issue(cmd::BattleOrder { op: BattleOp::Recall { figures: men } });
        t.seats[0].game.issue(cmd::BattleOrder { op: BattleOp::Pause });
        t.frames(20);
        let Table { seats, assets, .. } = &mut t;
        assert!(seats[1].game.battle.as_ref().unwrap().runner.selected_count(1) > 0, "the fighter holds men, on every copy");
        assert!(!seats[1].game.battle.as_ref().unwrap().paused);
        let s = &mut seats[1];
        s.game.prefs.battle_controls = scheme;
        press(s, assets);
        assert_eq!(s.screens.ids(), FIELD);
        let (x, y) = button(s);
        send(s, assets, &[Event::DoubleClick { x, y }, Event::Release { x, y }]);
        assert_eq!(s.screens.ids(), FIELD, "a quick second press is the same press");
        s.screens.update(&mut Ctx { game: &mut s.game, assets });
        assert!(s.game.battle.as_ref().unwrap().outbox.is_empty(), "its scheme is not announced");
        t.frames(30);
        let Table { seats, assets, .. } = &mut t;
        let s = &mut seats[1];
        let (road, _) = s.screens.watch_button(&s.game, 640).unwrap();
        for y in (0..480).step_by(8) {
            for x in (0..640).step_by(8).filter(|&x| !road.contains(x, y)) {
                let all = [
                    Event::Pointer { x, y },
                    Event::Click { x, y },
                    Event::Pointer { x: x + 40, y: y + 40 },
                    Event::Release { x: x + 40, y: y + 40 },
                    Event::DoubleClick { x, y },
                    Event::RightPress { x, y },
                    Event::RightClick { x, y },
                ];
                send(s, assets, &all[..1]);
                assert_eq!(s.screens.pointer(&s.game), l2_game::battlefield::Cursor::Arrow.into(), "at {x},{y}");
                send(s, assets, &all);
                assert_eq!(s.screens.ids(), FIELD, "at {x},{y}");
            }
        }
        for c in "1AHSVX".chars() {
            send(s, assets, &[Event::KeyDown(Key::CtrlChar(c)), Event::KeyDown(Key::Char(c))]);
        }
        let b = s.game.battle.as_ref().unwrap();
        assert!(s.game.net.outbox.is_empty() && b.outbox.is_empty(), "{scheme:?}: {:?} {:?}", s.game.net.outbox, b.outbox);
        assert_eq!(b.mode, Mode::Field);
        let was = b.cam;
        send(s, assets, &[Event::Click { x: OVERVIEW.x + 40, y: OVERVIEW.y + 40 }, Event::Release { x: OVERVIEW.x + 40, y: OVERVIEW.y + 40 }]);
        assert_ne!(s.game.battle.as_ref().unwrap().cam, was, "the small field still moves the view");
        s.screens.push(ScreenId::Leave);
        press(s, assets);
        assert_eq!(s.screens.ids().len(), 3, "not under a box");
        s.screens = Machine::new(ScreenId::Campaign);
        press(s, assets);
        press(s, assets);
        assert_eq!(s.screens.ids(), [ScreenId::Campaign]);
        t.frames(30);
        t.agree();
    }
}

/// Ablations: `!watches` at `autocalc` in `BattlefieldScreen::update`; `others_fight` in `looks_on` (the film's window, a side's words);
/// `!watches` in `decides` (the film).
#[test]
fn a_watched_battles_end_brings_the_map_and_its_report() {
    let Some(mut t) = fight(true) else { l2_testkit::skip!("no install") };
    let Table { seats, assets, .. } = &mut t;
    press(&mut seats[1], assets);
    let s = &mut seats[1];
    s.game.prefs.animations = true;
    let words = |s: &mut Seat| {
        s.game.battle.as_deref_mut().unwrap().mode = Mode::Outcome;
        picture(s, assets).pixels
    };
    let ours = words(s);
    s.screens.update(&mut Ctx { game: &mut s.game, assets });
    assert_eq!(s.screens.ids(), FIELD, "no film");
    let choice = std::mem::replace(&mut s.game.battle.as_deref_mut().unwrap().choice_owner, 0);
    assert!(words(s) == ours, "the neutral words");
    let b = s.game.battle.as_deref_mut().unwrap();
    (b.choice_owner, b.mode) = (choice, Mode::Field);
    b.autocalc = true;
    s.screens.update(&mut Ctx { game: &mut s.game, assets });
    assert!(s.game.net.outbox.is_empty(), "the fighter ends it: {:?}", s.game.net.outbox);
    s.game.battle.as_deref_mut().unwrap().autocalc = false;
    assert_eq!(s.screens.ids(), FIELD);
    t.seats[0].game.issue(cmd::BattleOrder { op: BattleOp::Autocalc });
    t.seats[0].game.issue(cmd::FinishBattle {});
    t.until("the report", |s| s.iter().all(|s| s.screens.top_id() == Some(ScreenId::BattleResult)));
    assert_eq!(t.seats[1].screens.ids(), [ScreenId::Campaign, ScreenId::BattleResult]);
    t.agree();
}

/// "Pause the battle". Ablation: `0x18 | 0x1A..` in `Machine::run_tooltips`.
#[test]
fn a_seat_that_watches_is_not_told_of_buttons_it_cannot_press() {
    let Some(mut t) = fight(true) else { l2_testkit::skip!("no install") };
    press(&mut t.seats[1], &t.assets);
    for (i, told) in [(0, true), (1, false)] {
        let s = &mut t.seats[i];
        s.game.prefs.tool_tips = true;
        send(s, &t.assets, &[Event::Pointer { x: 490, y: 465 }]);
        t.frames(200);
        let s = &mut t.seats[i];
        let with = picture(s, &t.assets);
        s.game.prefs.tool_tips = false;
        assert_eq!(!changed(&with, &picture(s, &t.assets)).is_empty(), told, "seat {i}");
    }
}

/// #722. Ablation: `hand_to_ai` for `HaltReason::Protocol` in `Live::report`.
#[test]
fn a_seat_that_watches_is_not_left_in_the_battle_by_a_broken_connection() {
    let Some(mut t) = fight(true) else { l2_testkit::skip!("no install") };
    let Table { seats, assets, .. } = &mut t;
    let s = &mut seats[1];
    press(s, assets);
    s.live.session.halt(HaltReason::Protocol { detail: "a bad packet".into() });
    for _ in 0..5 {
        s.live.pump(&mut s.game);
        s.screens.update(&mut Ctx { game: &mut s.game, assets });
    }
    assert!(s.game.net.halted.is_some() && s.game.battle.is_none());
    continue_alone(&mut s.game);
    for _ in 0..5 {
        s.screens.update(&mut Ctx { game: &mut s.game, assets });
    }
    assert!(!s.screens.ids().contains(&ScreenId::Battlefield), "{:?}", s.screens.ids());
}

fn changed(a: &Canvas, b: &Canvas) -> Vec<(i32, i32)> {
    (0..640 * 480).filter(|&i| a.pixels[i] != b.pixels[i]).map(|i| (i as i32 % 640, i as i32 / 640)).collect()
}

/// Ablations: `draw_watch` in `Machine::draw`; `words` in it; `concerns` in `others_fight`; `look_at_the_fighting`; `WORDS_W`.
#[test]
fn the_button_shows_only_during_others_fights_and_says_whose() {
    let Some(mut t) = fight(true) else { l2_testkit::skip!("no install") };
    let Table { seats, assets, .. } = &mut t;
    let s = &mut seats[1];
    let (r, _) = s.screens.watch_button(&s.game, 640).unwrap();
    let plain = picture(s, assets);
    s.game.prefs.map_in_fights = false;
    let bare = picture(s, assets);
    s.game.prefs.map_in_fights = true;
    let on = changed(&plain, &bare);
    assert!(on.len() > 3_000 && on.iter().all(|&(x, y)| (r.x - 1..=r.x + r.w).contains(&x) && (r.y - 1..=r.y + r.h).contains(&y)));
    let (x, y) = button(s);
    send(s, assets, &[Event::Pointer { x, y }]);
    let said = picture(s, assets);
    assert!(changed(&said, &plain).len() > 1_000, "its words");
    s.game.player_names[1] = PlayerName::new(&"W".repeat(NAME_MAX_TYPED));
    s.game.player_names[3] = s.game.player_names[1];
    let long = picture(s, assets);
    let at = changed(&long, &plain);
    assert!(!changed(&long, &said).is_empty(), "both names are in them");
    assert!(at.iter().all(|&(x, y)| x > 0 && x < r.x + r.w && y > 300), "on the map: {:?}", at.first());
    press(s, assets);
    let b = s.game.battle.as_ref().unwrap();
    let (cx, cy) = b.cam;
    let seen = |f: &&l2_sim::runner::Fighter| (cx..cx + 15).contains(&i32::from(f.x)) && (cy..cy + 14).contains(&i32::from(f.y));
    assert!(b.runner.fighters.iter().filter(seen).count() > 0, "men in view from {cx},{cy}");
    let fighter = &mut seats[0];
    fighter.screens = Machine::new(ScreenId::Campaign);
    assert!(fighter.screens.watch_button(&fighter.game, 640).is_none(), "not for a seat in the fight");
}
