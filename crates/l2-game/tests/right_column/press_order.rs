use super::overlays_part::world;
use l2_game::game::Assets;
use l2_game::input::{Event, Rect};
use l2_game::screen::{Ctx, ScreenId, Transition};
use l2_game::screens::{confirm::Ask, info, options::Page};
use l2_game::turn_clock::{passes_the_minimap_press, screen_byte, PASSES_THE_MINIMAP_PRESS};
use l2_game::Game;
use l2_kingdom::{Unit, UnitKind};

/// `Minimap_Click` (`0x0043253A`, `00430000.c:272-277`): `0x1E0..=0x25F`, `0x19..=0x98`.
const RASTER: Rect = Rect::new(0x1E0, 0x19, 0x80, 0x80);

fn meets_the_raster(r: Rect) -> bool {
    r.x < RASTER.x + RASTER.w && RASTER.x < r.x + r.w && r.y < RASTER.y + RASTER.h && RASTER.y < r.y + r.h
}

/// The press-taking tables `Screen_HandleInput` (`0x004BA9C8`) and `Screen_FrameInput`'s arms run before the
/// epilogue on the twelve screens of [`PASSES_THE_MINIMAP_PRESS`]: `(g_screenId, table, records, x, y, widget)`.
/// `0x1C`, `0x25` and `0x2E` have none. `0x04`'s y offset is `DAT_00553D2C << 4`; 0 here, its x alone clears.
const TABLES: [(u8, u32, usize, i32, i32, bool); 14] = [
    (0x0F, 0x004D_CA10, 6, 0, 0x18, false),
    (0x11, 0x004D_D388, 18, 0, 0, true),
    (0x1D, 0x004D_DF10, 6, 0, 0, true),
    (0x1D, 0x004D_CB18, 2, 0, 0, false),
    // All fourteen `Ui_OpenConfirm` (`0x0040E6F2`) calls pass (0xA0, 0xA0).
    (0x1E, 0x004D_D310, 2, 0xA0, 0xA0, true),
    (0x31, 0x004D_DCE8, 3, 0, 0, true),
    (0x39, 0x004D_DC10, 4, 0, 0, true),
    (0x42, 0x004D_DC70, 3, 0, 0, true),
    (0x43, 0x004D_DCB8, 2, 0, 0, true),
    // `FUN_00438990`, `FUN_00438A91`, `FUN_00437002`.
    (0x04, 0x004D_C530, 2, 0, 0, false),
    (0x04, 0x004D_C4D0, 3, 0, 0, false),
    (0x04, 0x004D_D640, 1, 8, 0x20, true),
    (0x04, 0x004D_C560, 3, 0, 0, false),
    (0x04, 0x004D_C5A8, 3, 0, 0, false),
];

/// #448: no control of the original's is over the raster, so its order (tables, arm, epilogue) shows nowhere.
/// Ablation: `0x11`'s x offset 0 → 0xE0 puts `SplitScreen_ToParent` on it.
#[test]
fn no_table_of_the_originals_reaches_the_raster() {
    let exe = l2_testkit::executable!();
    for (id, va, records, dx, dy, is_widget) in TABLES {
        let t = l2_testkit::pe::Table::at(&exe, va);
        for i in 0..records {
            let r = if is_widget { super::widget(&t, i, (dx, dy)) } else { super::hotspot(&t, i, (dx, dy)) };
            assert!(r.w > 0 && r.h > 0, "0x{id:02X} {va:#010X} record {i} is empty: {r:?}");
            // `0x04`'s rows slide down the panel with its text, so its columns alone are asked.
            let r = if id == 0x04 { Rect::new(r.x, RASTER.y, r.w, r.h) } else { r };
            assert!(!meets_the_raster(r), "0x{id:02X} {va:#010X} record {i}: {r:?}");
        }
    }
}

fn army(g: &mut Game, besieging: u8) -> usize {
    let mut u = Unit::new(UnitKind::Army, 1, 20, 20);
    u.men = 200;
    u.troops[0] = 200;
    u.county = 1;
    u.home_county = 1;
    u.owner_is_human = true;
    u.besieging_county = besieging;
    g.kingdom.campaign.units.spawn(u).expect("a free slot")
}

fn passing(g: &mut Game) -> Vec<ScreenId> {
    let (free, besieger) = (army(g, 0), army(g, 2));
    let mut ids = vec![
        ScreenId::Info(info::Target::Tile(0)),
        ScreenId::Info(info::Target::Unit(free)),
        ScreenId::Divide(free),
        ScreenId::DivideCastle(free, 1, (20, 20)),
        ScreenId::Conquest,
        ScreenId::Siege(besieger),
        ScreenId::Confirm(Ask::Quit),
        ScreenId::About,
        ScreenId::Ratings,
        ScreenId::Options(Page::Help),
        ScreenId::Options(Page::Advanced),
        ScreenId::Options(Page::Sound),
        ScreenId::Options(Page::Display),
    ];
    ids.extend((0..9).map(|job| ScreenId::Job(1, job)));
    ids
}

/// The screen acted on a left press at `(x, y)` in its own columns: it left, clicked or gave an order.
fn takes(id: ScreenId, g: &mut Game, a: &Assets, (x, y): (i32, i32)) -> bool {
    let before = g.kingdom.clone();
    let mut s = id.build();
    let y = y - s.origin_y();
    let t = s.handle(Event::Click { x, y }, &mut Ctx { game: g, assets: a });
    let acted = !matches!(t, Transition::Stay | Transition::Pass) || s.take_clicks() > 0 || g.kingdom != before;
    g.kingdom = before;
    acted
}

/// #448: `Machine::minimap_press` asks the raster before the screen's `handle`, where `Screen_FrameInput`
/// (`0x0042FF10`) runs the screen's tables and arm first (`00420000.c:6788`, `:7702`). Nothing shows it while no
/// control of a screen that passes the press is over the raster. A wider frame only moves the raster right of a
/// `Centred` box (C296), so x 480..640 in the box's own columns is every size.
/// `0x2E` takes any press, and the epilogue then writes `g_screenId = 0` over its `0x2F` (`:7500`, `:7709`).
/// Ablation: `divide::PARENT_BUTTON_X` 256 → 496.
#[test]
fn no_screen_that_passes_the_press_has_a_control_over_the_raster() {
    let (mut g, a) = world();
    let ids = passing(&mut g);
    let mut bytes: Vec<u8> = ids.iter().filter_map(|&id| screen_byte(id)).collect();
    bytes.sort_unstable();
    bytes.dedup();
    assert_eq!(bytes, PASSES_THE_MINIMAP_PRESS, "every screen that passes the press is probed");

    for id in ids {
        assert!(passes_the_minimap_press(id), "{id:?}");
        if id == ScreenId::Ratings {
            continue;
        }
        let over = (RASTER.x..640)
            .step_by(8)
            .flat_map(|x| (RASTER.y..RASTER.y + RASTER.h).step_by(8).map(move |y| (x, y)))
            .find(|&at| takes(id, &mut g, &a, at));
        assert_eq!(over, None, "{id:?} has a control under the minimap: the order of the two now shows");

        // The probe sees a control where there is one; `0x1C` answers a release alone (`:7525`).
        let seen = (0..RASTER.x)
            .step_by(8)
            .flat_map(|x| (24..480).step_by(8).map(move |y| (x, y)))
            .any(|at| takes(id, &mut g, &a, at));
        assert_eq!(seen, id != ScreenId::Conquest, "{id:?}: the probe finds its controls");
    }
}
