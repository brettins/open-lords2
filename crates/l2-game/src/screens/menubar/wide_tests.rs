//! #81: the menu bar and the boxes over a frame wider than 640 (C282).

use super::items::*;
use crate::game::{Assets, Game};
use crate::input::window;
use crate::screen::{Ctx, Machine, ScreenId};
use crate::screens::options::Page;
use crate::screens::saveload::Mode;

const WIDTHS: [i32; 3] = [640, 960, 1706];

/// The map's origin: its own 640 at the frame's right edge (`Machine::placed`).
fn map_origin(fw: i32) -> i32 {
    fw - 640
}

/// #81. Ablation, run: drop `bar_left` from `titles` and *File* is at frame x 330 at 960.
#[test]
fn file_starts_at_the_frames_left_edge_however_wide_the_map() {
    let mut assets = Assets::placeholder();
    let mut game = Game::new(1);
    let at_640 = titles(&Ctx { game: &mut game, assets: &assets });
    for fw in WIDTHS {
        assets.frame_w = fw;
        let t = titles(&Ctx { game: &mut game, assets: &assets });
        for (wide, narrow) in t.iter().zip(&at_640) {
            assert_eq!(wide.x + map_origin(fw), narrow.x, "frame {fw}");
            assert_eq!((wide.y, wide.w, wide.h), (narrow.y, narrow.w, narrow.h), "frame {fw}");
        }
        let hit = title_at(&Ctx { game: &mut game, assets: &assets }, t[0].x + 2, t[0].y + 2);
        assert_eq!(hit, Some(0), "frame {fw}: File answers where it is drawn");
    }
}

fn with_battle(game: &mut Game) {
    let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
    let army = |owner| l2_sim::runner::Army { troops: &[(l2_sim::Troop::Peasants, 8u16)], owner, human: true };
    let runner = l2_sim::runner::BattleRunner::deploy_armies(field, 0x5EED, army(1), army(2));
    game.battle = Some(Box::new(crate::battlefield::LiveBattle::new(runner, 0, 0, 0, None, 1, 1)));
}

/// #81: a battle keeps the bar's 640 until the battlefield widens.
/// Ablation, run: `bar_left` without its battle arm moves the battle's titles off its page.
#[test]
fn a_battles_titles_stay_where_the_original_draws_them() {
    let mut assets = Assets::placeholder();
    let mut game = Game::new(1);
    let at_640 = titles(&Ctx { game: &mut game, assets: &assets });
    with_battle(&mut game);
    assets.frame_w = 960;
    assert_eq!(titles(&Ctx { game: &mut game, assets: &assets }), at_640);
}

/// #81: a bystander seat stays on its wide map through realm 1's battle (`concerns`).
/// Ablation, run: drop the `concerns` clause and *File* is at frame x 330.
#[test]
fn a_bystander_seats_titles_stay_at_its_maps_left_edge() {
    let mut assets = Assets::placeholder();
    let mut game = Game::new(3);
    let at_640 = titles(&Ctx { game: &mut game, assets: &assets });
    game.seats = vec![(l2_net::PlayerSlot::new(0), 1), (l2_net::PlayerSlot::new(1), 2)];
    game.player = 2;
    with_battle(&mut game);
    assets.frame_w = 960;
    let t = titles(&Ctx { game: &mut game, assets: &assets });
    assert_eq!(t[0].x + map_origin(960), at_640[0].x);
}

/// #81. Each box the original centres on its 480-wide map area (centre x 240), as the
/// map's overlay: on the widened area `0..fw - 160` it is centred to within a pixel.
/// Ablation, run: drop `frame` from `OptionsScreen` and at 960 it sits 160 columns right.
#[test]
fn boxes_over_the_wide_map_centre_on_its_map_area() {
    let boxes = [
        ScreenId::Options(Page::Display),
        ScreenId::SaveLoad(Mode::Save),
        ScreenId::Help,
        ScreenId::About,
        ScreenId::Leave,
        ScreenId::BattlePrompt,
        ScreenId::BattleResult,
        ScreenId::Movie(crate::movie::Film::Battle { file: "battle" }),
        ScreenId::NetWait,
        ScreenId::NetHalt,
        ScreenId::Diplomacy,
        ScreenId::DiploCompose(2, 1),
        ScreenId::Info(crate::screens::info::Target::Tile(0)),
        ScreenId::Job(0, 0),
        ScreenId::Divide(0),
        ScreenId::Siege(0),
        ScreenId::Supplies(0),
        ScreenId::Court,
        ScreenId::Slider(crate::screens::slider::Spin::GameSpeed),
        ScreenId::Tip,
    ];
    for id in boxes {
        let mut m = Machine::new(ScreenId::Campaign);
        m.push(id);
        for fw in WIDTHS {
            let at = m.placed(fw).origins;
            assert_eq!(at[0], map_origin(fw), "{id:?} at {fw}: the map");
            let centre = at[1] + 240;
            assert!((centre - (fw - 160) / 2).abs() <= 1, "{id:?} at {fw}: centre {centre}");
        }
    }
}

/// C296: a job box opened from the village sits on the village, which keeps the map's place.
/// Ablation, run: drop the village arm from `Machine::placed` and at 960 the box is 160 left;
/// drop its `Job` test and the net box moves 160 right.
#[test]
fn a_job_box_over_the_village_sits_on_the_village() {
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::Village(1));
    m.push(ScreenId::Job(1, 8));
    let mut net = Machine::new(ScreenId::Campaign);
    net.push(ScreenId::Village(1));
    net.push(ScreenId::NetWait);
    for fw in WIDTHS {
        let at = m.placed(fw).origins;
        assert_eq!((at[1], at[2]), (map_origin(fw), map_origin(fw)), "at {fw}");
        assert_eq!(net.placed(fw).origins[2], (fw - 640) / 2, "at {fw}: a net box stays on the frame");
    }
}

/// #81: toggling Wide screen leaves the Options box where it is on the monitor, so the
/// row just pressed stays under the pointer. 4K, 1440p and 32:9, full screen.
/// Ablation, run: drop `frame` from `OptionsScreen` and at 4K it moves 640 pixels.
#[test]
fn the_options_box_keeps_its_place_on_the_monitor_when_wide_screen_toggles() {
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::Options(Page::Display));
    for (w, h) in [(3840u32, 2160u32), (2560, 1440), (5120, 1440)] {
        let s = window::scale(w, h) as i32;
        let monitor_x = |wide: bool| {
            let fw = window::frame_w(w, h, wide);
            let at = m.placed(fw as i32).origins;
            window::origin(w, h, fw).0 + at[1] * s
        };
        // An odd spare width (853 - 640) halves down: within one frame pixel.
        let moved = monitor_x(true) - monitor_x(false);
        assert!(moved.abs() < s, "{w}x{h}: moved {moved} monitor pixels");
    }
}

/// #81: the countdown, net boxes, wait glyph and heartbeat do not follow the box on top.
/// Ablation, run: `marks` returning `at.last()` for the countdown moves it 160 columns at 960.
#[test]
fn the_frame_wide_marks_stay_put_when_a_box_opens() {
    for fw in WIDTHS {
        let mut m = Machine::new(ScreenId::Campaign);
        let bare = m.marks(fw);
        m.push(ScreenId::Info(crate::screens::info::Target::Tile(0)));
        assert_eq!(m.marks(fw), bare, "frame {fw}");
        let (timer, net, left) = bare;
        assert_eq!(timer, map_origin(fw), "frame {fw}: the countdown by End turn");
        assert_eq!(net + left, 0, "frame {fw}: the glyph at the frame's left edge");
    }
    let mut page = Machine::new(ScreenId::Ratings);
    page.push(ScreenId::Info(crate::screens::info::Target::Tile(0)));
    assert_eq!(page.marks(960), (160, 160, 0), "a page: its own place");
}
