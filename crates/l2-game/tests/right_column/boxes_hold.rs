//! C465: `Prefs::boxes_hold`, an open box takes the presses `Screen_FrameInput` (`0x0042FF10`) lets past it.

use super::overlays_part::{raster, world};
use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::message::{category, Record};
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::screens::{confirm::Ask, county, info, map, options::Page};
use l2_game::Game;

fn world_with(holds: bool, fw: i32) -> (Game, Assets) {
    let (mut g, mut a) = world();
    g.prefs.boxes_hold = holds;
    a.frame_w = fw;
    (g, a)
}

fn click(m: &mut Machine, g: &mut Game, a: &Assets, x: i32, y: i32) {
    m.handle(Event::Click { x, y }, &mut Ctx { game: g, assets: a });
}

/// A letter up over the map, as `Msg_Pump` (`0x00472E46`) raises it.
fn letter(g: &mut Game, a: &Assets, group: u16, category: u8) -> Machine {
    let mut m = Machine::new(ScreenId::Campaign);
    let player = g.player;
    assert!(g.messages.enqueue(Record { to: 0, from: 2, group, category, ..Record::default() }, player));
    ticks(&mut m, g, a);
    assert_eq!(m.top_id(), Some(ScreenId::Message));
    m
}

fn ticks(m: &mut Machine, g: &mut Game, a: &Assets) {
    for _ in 0..4 {
        m.update(&mut Ctx { game: g, assets: a });
    }
}

/// The screens whose arm falls through to `Minimap_Click` (`0x0043253A`), C325. Ablation: the `boxes_hold` return in
/// `minimap_press`.
#[test]
fn a_box_over_the_map_keeps_the_small_maps_press() {
    let boxes = [
        ScreenId::Info(info::Target::Tile(0)),
        ScreenId::Job(1, 0),
        ScreenId::Confirm(Ask::Quit),
        ScreenId::About,
        ScreenId::Options(Page::Display),
        ScreenId::Options(Page::Advanced),
        ScreenId::Options(Page::Sound),
        ScreenId::Options(Page::Help),
    ];
    for fw in [640, 960] {
        for id in boxes {
            for (holds, top) in [(true, id), (false, ScreenId::Campaign)] {
                let (mut g, a) = world_with(holds, fw);
                let mut m = Machine::new(ScreenId::Campaign);
                m.push(id);
                let (x, y) = raster(fw);
                click(&mut m, &mut g, &a, x, y);
                assert_eq!(m.top_id(), Some(top), "{id:?} at {fw}, holds {holds}");
            }
        }
    }
}

/// C471's two boxes keep every press outside them. Ablation: `Page::Enhanced` or `Page::Quirks` out of `passes_the_minimap_press`,
/// with the `boxes_hold` return in `minimap_press`.
#[test]
fn our_own_option_boxes_keep_the_screen() {
    for id in [ScreenId::Options(Page::Enhanced), ScreenId::Options(Page::Quirks)] {
        for fw in [640, 960] {
            let (mut g, a) = world_with(true, fw);
            let mut m = Machine::new(ScreenId::Campaign);
            m.push(id);
            let court = map::SIDEBAR_BUTTONS[1].rect();
            for (x, y) in [raster(fw), (court.centre_x() + fw - 640, court.y + 8), (20, 10)] {
                click(&mut m, &mut g, &a, x, y);
                assert_eq!(m.top_id(), Some(id), "{id:?} at {fw}: ({x}, {y})");
            }
        }
    }
}

/// The village and the county panels keep the side panel. Ablation: `!boxes_hold` in `CountyScreen::handle`.
#[test]
fn the_side_panels_own_pages_keep_all_of_it() {
    let pages = county::PANELS.map(|p| ScreenId::County(1, p)).into_iter().chain([ScreenId::Village(1)]);
    for id in pages {
        for fw in [640, 960] {
            let (mut g, a) = world_with(true, fw);
            let mut m = Machine::new(ScreenId::Campaign);
            m.push(id);
            let (x, y) = raster(fw);
            click(&mut m, &mut g, &a, x, y);
            assert_eq!(m.top_id(), Some(ScreenId::Campaign), "{id:?} at {fw}: the small map");

            let mut m = Machine::new(ScreenId::Campaign);
            m.push(id);
            let court = map::SIDEBAR_BUTTONS[1].rect();
            click(&mut m, &mut g, &a, court.centre_x() + fw - 640, court.y + 8);
            assert_eq!(m.top_id(), Some(ScreenId::Court), "{id:?} at {fw}: the court");
        }
    }
}

/// Ablation: `letter_holds` answering false; its `None` arm answering true.
#[test]
fn a_plain_letter_keeps_every_press_but_the_maps() {
    let court = map::SIDEBAR_BUTTONS[1].rect();
    let end = map::END_TURN_BUTTON;
    for fw in [640, 960] {
        let side = fw - 640;
        let held = [(court.centre_x() + side, court.y + 8), (end.centre_x() + side, end.y + 8), raster(fw), (20, 10)];
        for (x, y) in held {
            let (mut g, a) = world_with(true, fw);
            let mut m = letter(&mut g, &a, 130, category::NOTICE);
            click(&mut m, &mut g, &a, x, y);
            ticks(&mut m, &mut g, &a);
            assert_eq!(m.ids(), [ScreenId::Campaign, ScreenId::Message], "({x}, {y}) at {fw}");
            assert!(g.messages.is_open());
        }
        let (mut g, a) = world_with(true, fw);
        let mut m = letter(&mut g, &a, 130, category::NOTICE);
        click(&mut m, &mut g, &a, 12, 440);
        assert!(!g.messages.is_open(), "the map closes it at {fw}");

        let (mut g, a) = world_with(false, fw);
        let mut m = letter(&mut g, &a, 130, category::NOTICE);
        click(&mut m, &mut g, &a, court.centre_x() + side, court.y + 8);
        assert_eq!(m.top_id(), Some(ScreenId::Court), "the original's at {fw}");
    }
}

/// An alliance offer: the court opens, and the letter is back to be answered when the court closes. Ablation: the
/// `letters_wait_to_be_read` arm of `letter_holds`; `END_TURN_BUTTON` dropped.
#[test]
fn a_lords_request_waits_while_the_side_panel_is_used() {
    let (mut g, a) = world_with(true, 960);
    g.presentation_quirks.letters_wait_to_be_read = true;
    let offer = |g: &Game| g.messages.open().and_then(|r| r.answer_widgets()).is_some();
    let mut m = letter(&mut g, &a, 248, category::ALLIANCE_PROMPT);
    assert!(offer(&g));

    let end = map::END_TURN_BUTTON;
    click(&mut m, &mut g, &a, end.centre_x() + 320, end.y + 8);
    click(&mut m, &mut g, &a, 12, 440);
    assert!(offer(&g), "End turn and the map are held");
    let (x, y) = raster(960);
    click(&mut m, &mut g, &a, x, y);
    ticks(&mut m, &mut g, &a);
    assert_eq!((m.top_id(), offer(&g)), (Some(ScreenId::Message), true), "the small map moves under it");

    let court = map::SIDEBAR_BUTTONS[1].rect();
    click(&mut m, &mut g, &a, court.centre_x() + 320, court.y + 8);
    ticks(&mut m, &mut g, &a);
    assert_eq!((m.top_id(), g.messages.is_open()), (Some(ScreenId::Court), false));
    m.handle(Event::RightClick { x: 320, y: 240 }, &mut Ctx { game: &mut g, assets: &a });
    ticks(&mut m, &mut g, &a);
    assert_eq!((m.top_id(), offer(&g)), (Some(ScreenId::Message), true), "back, unanswered");
}

/// B357 kept: the court would throw the offer away. Ablation: `letters_wait_to_be_read` in `letter_holds`.
#[test]
fn a_lords_request_holds_the_side_panel_where_it_would_be_lost() {
    let (mut g, a) = world_with(true, 640);
    let mut m = letter(&mut g, &a, 248, category::ALLIANCE_PROMPT);
    let court = map::SIDEBAR_BUTTONS[1].rect();
    click(&mut m, &mut g, &a, court.centre_x(), court.y + 8);
    assert_eq!(m.top_id(), Some(ScreenId::Message));
}

/// `Prompt::Garrison` asks about the player's own order. Ablation: its arm of `letter_holds`.
#[test]
fn the_garrison_question_holds_the_side_panel() {
    let (mut g, a) = world_with(true, 640);
    g.presentation_quirks.letters_wait_to_be_read = true;
    let mut m = letter(&mut g, &a, 166, category::GARRISON_PROMPT);
    let court = map::SIDEBAR_BUTTONS[1].rect();
    click(&mut m, &mut g, &a, court.centre_x(), court.y + 8);
    assert_eq!(m.top_id(), Some(ScreenId::Message));
}

/// The label `Industry_ToggleFromMap` (`0x0043D309`) floats. Ablation: the `TIP` filter of `letter_holds`.
#[test]
fn the_label_of_a_switched_industry_holds_nothing() {
    let (mut g, a) = world_with(true, 640);
    let mut m = letter(&mut g, &a, 230, category::TIP);
    let court = map::SIDEBAR_BUTTONS[1].rect();
    click(&mut m, &mut g, &a, court.centre_x(), court.y + 8);
    assert_eq!(m.top_id(), Some(ScreenId::Court));
}

/// A letter read over the village (B63). Ablation: `letter_holds` answering false there, and the court opens; its
/// `Release`, and the village's corner closes it.
#[test]
fn a_letter_over_the_village_holds_it() {
    use l2_game::screens::village::VillageScreen;
    let court = map::SIDEBAR_BUTTONS[1].rect();
    let (mut g, a) = world_with(true, 640);
    g.kingdom.options.advanced_farming = true;
    let corner = VillageScreen::ok_button(VillageScreen::top_y(&Ctx { game: &mut g, assets: &a }));
    let player = g.player;
    assert!(g.messages.enqueue(Record { to: 0, group: 130, category: category::NOTICE, ..Record::default() }, player));
    assert!(g.messages.pull());
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::Village(1));
    m.push(ScreenId::Message);
    for (x, y) in [(court.centre_x(), court.y + 8), (corner.x + 12, corner.y + 12)] {
        click(&mut m, &mut g, &a, x, y);
        m.handle(Event::Release { x, y }, &mut Ctx { game: &mut g, assets: &a });
        assert_eq!(m.ids(), [ScreenId::Campaign, ScreenId::Village(1), ScreenId::Message], "({x}, {y})");
    }
}
