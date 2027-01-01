//! C472: `Prefs::map_in_fights`, the map of a seat that does not fight, over TCP on 127.0.0.1.

use crate::open_boxes::{table, Seat, Table};
use l2_game::battlefield::BattleOp;
use l2_game::command as cmd;
use l2_game::input::Event;
use l2_game::message::{category, Record};
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::screens::{battle::REPORT_FRAMES, map::SPLIT_SLIDER};
use l2_game::{game::Assets, turn};
use l2_kingdom::victory::Outcome;
use l2_view::{campaign, chrome, Canvas};

/// Realm 1 takes the field against realm 3, which no seat plays; seat 1 is realm 2.
fn fight(on: bool) -> Option<Table> {
    let mut t = table(3)?;
    t.seats[1].game.prefs.map_in_fights = on;
    t.attack();
    t.seats[0].game.issue(cmd::TakeTheField {});
    t.until("the field", |s| s.iter().all(|s| s.game.battle.is_some()));
    t.frames(5);
    Some(t)
}

fn picture(s: &mut Seat, assets: &Assets) -> Canvas {
    let mut c = Canvas::screen();
    s.screens.draw(&Ctx { game: &mut s.game, assets }, &mut c);
    c
}

/// Ablations: `others_fight` in `BattlePromptScreen::update`; `map_in_fights` in `others_fight`.
#[test]
fn the_others_see_the_map_while_two_fight_and_classic_keeps_the_box() {
    for on in [false, true] {
        let Some(mut t) = fight(on) else { l2_testkit::skip!("no install") };
        let top = if on { ScreenId::Campaign } else { ScreenId::BattlePrompt };
        assert_eq!(t.seats[1].screens.top_id(), Some(top));
        assert_eq!(t.seats[0].screens.top_id(), Some(ScreenId::Battlefield));
        t.seats[0].game.issue(cmd::BattleOrder { op: BattleOp::Autocalc });
        t.seats[0].game.issue(cmd::FinishBattle {});
        t.until("the report", |s| s.iter().all(|s| s.screens.top_id() == Some(ScreenId::BattleResult)));
        t.seats[0].close(&t.assets);
        t.frames(REPORT_FRAMES + 20);
        assert!(t.seats.iter().all(|s| s.screens.top_id() == Some(ScreenId::Campaign) && !turn::turn_in_flight(&s.game)));
        t.agree();
    }
}

/// Points 6 apart over the whole frame, left and right click. Ablations: `|| fight` in `MapScreen::handle` with `map_input_shut`; `looks`
/// (no county is chosen); the letter's wait in `pump_messages`; the fight's arm in `MapScreen::update`.
#[test]
fn a_seat_that_looks_on_gives_no_order_and_gets_no_letter() {
    let Some(mut t) = fight(true) else { l2_testkit::skip!("no install") };
    let mut chosen = std::collections::BTreeSet::new();
    let s = &mut t.seats[1];
    for y in (0..480).step_by(6) {
        for x in (0..640).step_by(6) {
            let mut ctx = Ctx { game: &mut s.game, assets: &t.assets };
            for e in [Event::Pointer { x, y }, Event::Click { x, y }, Event::Release { x, y }, Event::RightClick { x, y }] {
                s.screens.handle(e, &mut ctx);
            }
            assert!(s.game.net.outbox.is_empty(), "an order at {x},{y}: {:?}", s.game.net.outbox);
            assert_eq!(s.screens.ids(), [ScreenId::Campaign], "at {x},{y}");
            chosen.insert(s.game.selected);
        }
    }
    assert!(chosen.len() > 3, "the small map moves the view: {chosen:?}");
    let army = s.game.kingdom.campaign.units.iter().find(|u| u.1.owner == 2).expect("an army").0;
    s.game.begin_move_order = Some(army);
    let me = s.game.player;
    s.game.messages.enqueue(Record { group: 1, category: category::NOTICE, ..Record::default() }, me);
    t.frames(5);
    assert_eq!(t.seats[1].screens.ids(), [ScreenId::Campaign], "the letter waits");
    assert_eq!(t.seats[1].game.begin_move_order, Some(army), "and so does the order");
    t.agree();
}

/// Ablations: `slider_held &= !fight` in `MapScreen::handle`; the fight's arm in `Machine::run_tips`.
#[test]
fn a_slider_let_go_under_the_prompt_gives_no_order_and_no_tip_opens() {
    let Some(mut t) = table(3) else { l2_testkit::skip!("no install") };
    t.seats[1].game.prefs.map_in_fights = true;
    let (x, y) = (SPLIT_SLIDER.x + 60, SPLIT_SLIDER.y + 20);
    let s = &mut t.seats[1];
    s.game.selected = (1..s.game.kingdom.counties.len() as u8).find(|&c| s.game.is_players(c)).expect("a county");
    s.screens.handle(Event::Click { x, y }, &mut Ctx { game: &mut s.game, assets: &t.assets });
    assert!(!s.game.net.outbox.is_empty(), "the slider is held");
    t.attack();
    let s = &mut t.seats[1];
    s.screens.handle(Event::Release { x, y }, &mut Ctx { game: &mut s.game, assets: &t.assets });
    t.seats[0].game.issue(cmd::TakeTheField {});
    t.until("the map", |s| s[1].screens.top_id() == Some(ScreenId::Campaign));
    let s = &mut t.seats[1];
    s.screens.handle(Event::Pointer { x: x + 20, y }, &mut Ctx { game: &mut s.game, assets: &t.assets });
    assert!(s.game.net.outbox.is_empty(), "{:?}", s.game.net.outbox);
    s.game.prefs.tip_screens = true;
    t.frames(200);
    assert_eq!(t.seats[1].screens.ids(), [ScreenId::Campaign], "no tip");
    t.agree();
}

/// Ablation: the fight's arm in `pump_messages`. A tip's host over the prompt pulls the oldest letter.
#[test]
fn a_letter_open_over_the_prompt_is_put_aside_when_the_fight_starts() {
    let Some(mut t) = table(3) else { l2_testkit::skip!("no install") };
    t.seats[1].game.prefs.map_in_fights = true;
    t.attack();
    let s = &mut t.seats[1];
    let me = s.game.player;
    s.game.messages.enqueue(Record { group: 1, category: category::NOTICE, ..Record::default() }, me);
    assert!(l2_game::tip::show(&mut s.game, l2_game::tip::group::INVASIONS));
    t.frames(5);
    assert_eq!(t.seats[1].screens.top_id(), Some(ScreenId::Message));
    assert_eq!(t.seats[1].game.messages.open().map(|r| r.group), Some(1), "the older one");
    t.seats[0].game.issue(cmd::TakeTheField {});
    t.until("the field", |s| s.iter().all(|s| s.game.battle.is_some()));
    t.frames(5);
    assert_eq!(t.seats[1].screens.ids(), [ScreenId::Campaign]);
    t.agree();
}

/// C346. Ablation: `is_over` in the fight's arm of `pump_messages`.
#[test]
fn a_beaten_seat_keeps_its_ending_letter_when_the_others_fight() {
    let Some(mut t) = fight(true) else { l2_testkit::skip!("no install") };
    let s = &mut t.seats[1];
    (s.game.campaign.outcome, s.game.prefs.animations) = (Outcome::Lost, false);
    let me = s.game.player;
    s.game.messages.enqueue(Record { from: me, group: 224, category: category::ENDING, ..Record::default() }, me);
    t.frames(5);
    assert_eq!(t.seats[1].screens.ids(), [ScreenId::Campaign, ScreenId::Message]);
}

/// Ablations: `draw_fight` in `Machine::draw`; either name in it; its `swatch`; `concerns` in `others_fight`.
#[test]
fn the_map_says_who_fights_and_only_during_the_fight() {
    let Some(mut t) = fight(true) else { l2_testkit::skip!("no install") };
    let Table { seats, assets, .. } = &mut t;
    let s = &mut seats[1];
    let with = picture(s, assets);
    s.game.prefs.map_in_fights = false;
    let without = picture(s, assets);
    s.game.prefs.map_in_fights = true;
    let drawn: Vec<(usize, usize)> = (0..640 * 480).map(|i| (i % 640, i / 640)).filter(|&(x, y)| with.at(x, y) != without.at(x, y)).collect();
    let (right, foot) = (drawn.iter().map(|p| p.0).max().unwrap_or(0), drawn.iter().map(|p| p.1).max().unwrap_or(0));
    assert!(right > 60 && right < chrome::minimap_hit_area().x0 as usize, "to {right}");
    assert!(drawn.iter().all(|p| p.1 as i32 >= campaign::TOP_BAR_H) && foot < campaign::TOP_BAR_H as usize + 40, "to {foot}");
    let shield = chrome::realm_pen(s.game.kingdom.realms[1].shield_index).expect("a colour");
    assert!(drawn.iter().filter(|&&(x, y)| with.at(x, y) == shield).count() >= 25, "the fighter's colour");
    s.game.player_names[1] = l2_game::text::PlayerName::new(&"W".repeat(l2_game::text::NAME_MAX_TYPED));
    let long = picture(s, assets);
    assert!((0..60).any(|y| (right + 20..right + 60).any(|x| long.at(x, y) != without.at(x, y))), "the fighter's own name");
    s.game.player_names[3] = s.game.player_names[1];
    let both = picture(s, assets);
    let edge = chrome::minimap_hit_area().x0 as usize;
    let end = (edge - 20..640).filter(|&x| (campaign::TOP_BAR_H as usize..60).any(|y| both.at(x, y) != without.at(x, y))).count();
    assert_eq!(end, 0, "two of the longest names end on the map");
    let fighter = &mut seats[0];
    fighter.screens = Machine::new(ScreenId::Campaign);
    let [on, off] = [true, false].map(|on| {
        fighter.game.prefs.map_in_fights = on;
        picture(fighter, assets).pixels
    });
    assert!(on == off, "not for a seat in the fight");
}

/// The outcome window is the battlefield's own drawing. Ablations: `w.contains` in `draw_chat`; `outcome_window`'s `filmed`.
#[test]
fn the_lines_go_round_the_battles_outcome_window() {
    let Some(mut t) = fight(true) else { l2_testkit::skip!("no install") };
    let s = &mut t.seats[0];
    s.screens.handle(Event::Pointer { x: 600, y: 20 }, &mut Ctx { game: &mut s.game, assets: &t.assets });
    for filmed in [false, true] {
        s.game.prefs.animations = filmed;
        s.game.battle.as_deref_mut().unwrap().mode = l2_game::battlefield::Mode::Outcome;
        s.game.net.chat.close();
        let bare = picture(s, &t.assets);
        for _ in 0..8 {
            s.game.net.chat.hear(l2_game::net::chat::Line { name: "Matilda".into(), shield: 2, text: "Shall we march on the baron in spring, or wait?".into() });
        }
        let with = picture(s, &t.assets);
        let rows: Vec<i32> = (0..bare.pixels.len()).filter(|&i| bare.pixels[i] != with.pixels[i] && (20..400).contains(&(i % 640))).map(|i| i as i32 / 640).collect();
        let foot = if filmed { 0x30 + 0x16 * 16 } else { 0x90 + 0x0A * 16 };
        assert!(!rows.is_empty() && rows.iter().all(|&y| y >= foot), "{filmed}: {:?}", rows.first());
    }
}
