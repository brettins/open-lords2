//! C451: a season's letters about the seat's counties on one scroll.

use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::message::{self, category, Record};
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::screens::map::SEASON_ARROW;
use l2_game::screens::message::season::layout;
use l2_game::Game;
use l2_kingdom::event::EventKind;

use super::{army, groups, season, told, world};

pub(super) fn busy(one_scroll: bool) -> Game {
    let mut g = world();
    (g.prefs.season_scroll, g.prefs.boxes_hold) = (one_scroll, one_scroll);
    g.kingdom.options.advanced_farming = true;
    g.kingdom.counties[1].dryness = l2_kingdom::weather::DRYNESS_MAX;
    g.kingdom.counties[2].happiness = 0;
    army(&mut g, 1, 1, 400);
    g.kingdom.realms[1].gold = 0;
    g
}

pub(super) fn frames(m: &mut Machine, g: &mut Game, a: &Assets, n: usize) {
    for _ in 0..n {
        m.update(&mut Ctx { game: g, assets: a });
    }
}

pub(super) fn click(m: &mut Machine, g: &mut Game, a: &Assets, x: i32, y: i32) {
    m.handle(Event::Click { x, y }, &mut Ctx { game: g, assets: a });
    m.handle(Event::Release { x, y }, &mut Ctx { game: g, assets: a });
}

pub(super) fn close(m: &mut Machine, g: &mut Game, a: &Assets) {
    m.handle(Event::RightClick { x: 200, y: 200 }, &mut Ctx { game: g, assets: a });
}

pub(super) fn open(g: &Game) -> Option<(u8, u16, u8)> {
    g.messages.open().map(|r| (r.category, r.group, r.county))
}

pub(super) fn on_the_map(g: &mut Game, a: &Assets) -> Machine {
    season(g);
    let mut m = Machine::new(ScreenId::Campaign);
    for _ in 0..50 {
        frames(&mut m, g, a, 1);
        match g.messages.open().map(|r| r.category) {
            Some(category::SEASON) => return m,
            Some(_) => close(&mut m, g, a),
            None => {}
        }
    }
    panic!("the scroll never opened: {:?}", g.messages);
}

/// Ablation: `as_one` in `season_letters::post`.
#[test]
fn two_letters_about_counties_become_one_scroll_and_the_unpaid_troops_keep_their_own() {
    let mut classic = busy(false);
    let ring = season(&mut classic);
    for g in [0x8F, 0x92, 0x10E] {
        told(&ring, g);
    }
    assert_eq!(told(&ring, 0x8F).category, category::NOTICE, "Weather_UpdateAll 0x00449889 names no county");

    let mut g = busy(true);
    let ring = season(&mut g);
    assert_eq!(ring.iter().filter(|r| r.category == category::SEASON).count(), 1);
    told(&ring, 0x10E);
    assert_eq!(ring.len(), 2, "{:?}", groups(&ring));
    let rows: Vec<(u8, Vec<u16>)> = g.season.rows().iter().map(|r| (r.county, groups(&r.letters))).collect();
    assert_eq!(rows, [(1, vec![0x8F]), (2, vec![0x92])]);
}

/// Ablation: `name_the_county` in `season_letters::post`.
#[test]
fn a_letter_alone_opens_as_it_did_and_names_its_county() {
    let mut g = busy(true);
    g.kingdom.counties[2].happiness = 70;
    let ring = season(&mut g);
    let r = told(&ring, 0x8F);
    assert_eq!((r.category, r.county), (category::COUNTY_TALL, 1));
    assert!(!ring.iter().any(|r| r.category == category::SEASON));
}

/// Ablation: `go_to` in `message::visit`, or `enqueue_next` as `enqueue`.
#[test]
fn a_rows_arrow_goes_to_the_county_and_opens_its_letters_first() {
    let a = Assets::placeholder();
    let mut g = busy(true);
    g.map_slot = 4;
    let mut m = on_the_map(&mut g, &a);
    g.messages.enqueue(Record { to: 1, group: 0x10E, ..Record::default() }, 1);
    g.selected = 1;
    let r = layout(&g.season.rows(), 0).arrow(1);
    click(&mut m, &mut g, &a, r.x + 4, r.y + 4);
    assert_eq!(open(&g).map(|o| o.0), Some(category::SEASON), "Widget_Test 0x0040DA1E kind 5 waits");
    for _ in 0..40 {
        frames(&mut m, &mut g, &a, 1);
        if open(&g).is_some_and(|o| o.0 != category::SEASON) {
            break;
        }
    }
    assert_eq!(open(&g), Some((category::COUNTY_NOTICE, 0x92, 2)));
    assert_eq!((g.season.go_to, g.selected), (None, 2), "the map took it");
    close(&mut m, &mut g, &a);
    frames(&mut m, &mut g, &a, 3);
    assert_eq!(open(&g).map(|o| o.1), Some(0x10E), "the letter that waited");
}

/// Ablation: `season_scroll_due` in `post_event`; `still_sealed`'s `event_posted`.
#[test]
fn an_event_keeps_its_secret_until_its_county_is_visited() {
    let a = Assets::placeholder();
    let mut g = busy(true);
    season(&mut g);
    g.selected = 2;
    let c = &mut g.kingdom.counties[2];
    (c.event_fired, c.event_id) = (true, EventKind::Plague.id());
    g.event_posted[2] = false;
    let letter = Record { to: 1, group: EventKind::Plague.id(), category: category::EVENT, county: 2, ..Record::default() };
    g.season.letters.push(letter);
    let mut m = Machine::new(ScreenId::Campaign);
    frames(&mut m, &mut g, &a, 10);
    while open(&g).is_some_and(|o| o.0 != category::SEASON) {
        close(&mut m, &mut g, &a);
        frames(&mut m, &mut g, &a, 3);
    }
    assert!(message::still_sealed(&g, &letter), "Event_Post 0x00448D7E waits for the scroll");
    let row = g.season.rows()[1].clone();
    message::visit(&mut g, &row);
    assert!(!message::still_sealed(&g, &letter));
    assert_eq!(g.messages.waiting().iter().filter(|r| r.category == category::EVENT).count(), 1, "once");
}

/// Ablation: the `season_arrow` arm of `MapScreen::handle`; `is_open` in `message::reopen`.
#[test]
fn the_arrow_in_the_top_bar_opens_the_scroll_again() {
    let a = Assets::placeholder();
    let mut g = busy(true);
    let mut m = on_the_map(&mut g, &a);
    let (x, y) = (SEASON_ARROW.x + 4, SEASON_ARROW.y + 4);
    close(&mut m, &mut g, &a);
    while !g.messages.is_empty() {
        frames(&mut m, &mut g, &a, 2);
        close(&mut m, &mut g, &a);
    }
    g.kingdom.turn.players_turn_open = true;
    g.kingdom.turn.phase = l2_kingdom::Phase::PlayersTurn;
    click(&mut m, &mut g, &a, x, y);
    frames(&mut m, &mut g, &a, 2);
    assert_eq!(open(&g).map(|o| o.0), Some(category::SEASON));
    click(&mut m, &mut g, &a, x, y);
    assert!(g.messages.waiting().is_empty(), "not twice");
    close(&mut m, &mut g, &a);
    g.messages.enqueue(Record { to: 1, group: 0x10E, ..Record::default() }, 1);
    frames(&mut m, &mut g, &a, 2);
    assert_eq!(open(&g).map(|o| o.1), Some(0x10E));
    message::reopen(&mut g);
    assert!(g.messages.waiting().is_empty(), "nothing behind an open letter");

    g.season = Default::default();
    assert_eq!(l2_game::screens::map::season_arrow(&g), None);
}

/// The save keeps `last_report`, not the list. Ablation: `from_the_save` in `decode`.
#[test]
fn a_loaded_game_has_the_list_too() {
    let mut g = busy(true);
    season(&mut g);
    let bytes = l2_game::save::encode(&g);
    let back = l2_game::save::decode(&bytes, g.kingdom.tables.clone()).expect("our own save");
    assert_eq!(back.season.letters, g.season.letters);
}

/// Ablation: `drop_season_scroll` in `season_letters::post`.
#[test]
fn a_scroll_left_open_goes_with_its_season() {
    let a = Assets::placeholder();
    let mut g = busy(true);
    on_the_map(&mut g, &a);
    g.messages.enqueue(message::scroll(1), 1);
    l2_game::season_letters::post(&mut g, &Default::default());
    assert!(!g.messages.season_scroll_due(), "{:?}", g.messages);
}

/// `net::resume` and `net::resync` seat another player in the host's world. Ablation: `game.player` in
/// `from_the_save`; `drop_season_scroll` there.
#[test]
fn another_seat_in_the_same_world_gets_its_own_list() {
    let mut g = busy(true);
    season(&mut g);
    assert!(g.messages.season_scroll_due());
    g.player = 2;
    message::from_the_save(&mut g);
    assert!(g.season.letters.iter().all(|r| r.to == 2), "{:?}", g.season);
    g.last_report = None;
    message::from_the_save(&mut g);
    assert!(!g.messages.season_scroll_due());
}

/// Nine counties whose last rows are tall: six rows fit at one step and five at the next. Ablation: the rows'
/// widgets before the list's in `Layout::widgets`.
#[test]
fn holding_a_list_arrow_never_opens_a_county() {
    let a = Assets::placeholder();
    let mut g = busy(true);
    let mut m = on_the_map(&mut g, &a);
    let row = |c: u8| vec![Record { to: 1, county: c, group: 0x92, ..Record::default() }; if c > 7 { 3 } else { 1 }];
    g.season.letters = (1..=9).flat_map(row).collect();
    for arrow in [1, 0] {
        let r = layout(&g.season.rows(), 0).scroll_arrows()[arrow];
        m.handle(Event::Click { x: r.x + 4, y: r.y + 4 }, &mut Ctx { game: &mut g, assets: &a });
        frames(&mut m, &mut g, &a, 200);
        assert_eq!(open(&g).map(|o| o.0), Some(category::SEASON), "arrow {arrow}");
        m.handle(Event::Release { x: r.x + 4, y: r.y + 4 }, &mut Ctx { game: &mut g, assets: &a });
    }
    assert_eq!(g.season.go_to, None);
}

/// `g_diploWidgets` (`0x004DD940`) is 50 a row with arrows 32 high, 18 apart [V]. Ablations: `row_step`; `spare` in `layout`.
#[test]
fn rows_keep_the_originals_spacing_and_a_long_list_scrolls() {
    let row = |county, n| message::Row { county, letters: vec![Record::default(); n] };
    for (rows, shown) in [(vec![row(1, 1), row(2, 2)], 2), ((1..=14).map(|c| row(c, 1 + usize::from(c % 3))).collect(), 5)] {
        let l = layout(&rows, 0);
        assert_eq!(l.rows.len(), shown);
        for i in 1..shown {
            assert!(l.arrow(i).y - l.arrow(i - 1).y - 32 >= 18, "rows {i}");
        }
        assert!(l.frame.y >= 24 && l.frame.y + l.frame.h <= 480, "{:?}", l.frame);
        let end = layout(&rows, usize::MAX);
        assert_eq!(end.frame, l.frame, "the scroll keeps its size");
        for l in [&l, &end] {
            let (last, h) = l.rows[shown.min(l.rows.len()) - 1];
            let gap = l.frame.y + l.frame.h - 0x37 - last - h;
            assert!((4..=16).contains(&gap), "{gap} under the last row");
        }
    }
}

/// FUN_004BB978 `0x004BB978`: any letter stops a single player's ticks [V]. Ablation: `holds_the_world`.
#[test]
fn the_world_moves_behind_a_plain_letter_but_waits_for_a_question() {
    use l2_game::screen::tick_gate::holds_the_world;
    let mut g = world();
    let alliance = Record { to: 1, from: 2, group: 1, category: category::ALLIANCE_PROMPT, ..Record::default() };
    let plain = Record { to: 1, group: 0x10E, ..Record::default() };
    let ending = Record { category: category::ENDING, ..plain };
    for (one_scroll, r, holds) in
        [(false, plain, true), (true, plain, false), (true, alliance, true), (true, ending, true)]
    {
        g.prefs.season_scroll = one_scroll;
        g.messages.reopen(r, 100);
        assert_eq!(holds_the_world(&g), holds, "{one_scroll} {r:?}");
    }
}

/// Ablation: `holds_the_world` in `Machine::ticks_withheld`.
#[test]
fn the_season_runs_on_behind_the_scroll() {
    let a = Assets::placeholder();
    for (one_scroll, moves) in [(true, true), (false, false)] {
        let mut g = busy(true);
        let mut m = on_the_map(&mut g, &a);
        g.prefs.season_scroll = one_scroll;
        let before = g.kingdom.turn.phase;
        frames(&mut m, &mut g, &a, 400);
        assert_eq!(g.kingdom.turn.phase != before, moves, "from {before:?}");
        assert_eq!(open(&g).map(|o| o.0), Some(category::SEASON), "still open to read");
    }
}
