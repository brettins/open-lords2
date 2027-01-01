//! C300: the battle's camera, hit tests and edge scroll on a frame wider than 640.

use super::*;
use l2_view::fine::Ratio;
use l2_sim::terrain::DIM;

fn battle() -> LiveBattle {
    let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
    let army = |owner| l2_sim::runner::Army { troops: &[(l2_sim::Troop::Peasants, 8u16)], owner, human: true };
    let runner = l2_sim::runner::BattleRunner::deploy_armies(field, 0x5EED, army(1), army(2));
    LiveBattle::new(runner, 0, 0, 0, None, 1, 1)
}

/// C300. The original window keeps its cells: the cell under its centre is the same
/// at 640 and wider, and the new columns either side are more of the field.
/// Ablation, run: `cell_at` from `VIEW.x` instead of `wide.x(0)` misses by five cells at 960.
#[test]
fn widening_keeps_the_cells_under_the_original_window() {
    let mut b = battle();
    b.cam = (30, 30);
    let centre = b.cell_at(240, 248);
    b.fit(960, Ratio::ONE);
    assert_eq!(b.cam, (30, 30), "the camera keeps the window");
    let w = b.wide;
    assert_eq!(b.cell_at(w.x(0) + 240, 248), centre);
    assert_eq!(b.cell_at(w.left, 248).0 as i32, 30 + w.first(), "the field's first column");
    assert_eq!(b.cell_at(479, 248).0 as i32, 30 + w.last(), "the column by the panel");
    assert!(b.view().contains(w.left, 100) && !b.view().contains(480, 100));
}

/// C300: `FUN_0047ED34`'s clamp at the new width shows cell 0 and cell 79 whole.
/// Ablation, run: `clamp_cam` with `VIEW_COLS` lets the left columns run off the field.
#[test]
fn the_wide_camera_stops_with_the_fields_edge_at_the_frames() {
    let mut b = battle();
    b.fit(960, Ratio::ONE);
    b.look_at((0, 0));
    assert_eq!(b.cam.0 + b.wide.first_whole(), 0, "cell 0 is the first column, whole");
    b.look_at((79, 0));
    assert_eq!(b.cam.0 + b.wide.last_whole(), DIM as i32 - 1, "cell 79 is the last whole column");
}

/// C300, C285: over a wide field `Map_EdgeScroll`'s west edge is the frame's
/// left pixel, the field being `Frame::Wide` (`Machine::scroll_dir`).
/// Ablation, run: `BattlefieldScreen::frame` as `Page` and frame x 0 at 960 is no edge.
#[test]
fn the_west_edge_scroll_is_the_frames_left_pixel() {
    use l2_view::campaign::Dir;
    let game = crate::Game::new(1);
    let mut m = crate::screen::Machine::new(crate::screen::ScreenId::Battlefield);
    m.pointer_in = true;
    for (fw, x, want) in [(960, 0, Some(Dir::W)), (960, 100, None), (640, 0, Some(Dir::W))] {
        m.pointer = (x, 200);
        assert_eq!(m.scroll_dir(&game, fw), want, "frame {fw}, x {x}");
    }
}

/// C285: a pointer left at frame x 900 when the frame narrows to 640 is no edge.
/// Ablation, run: drop the `shown` filter from `Machine::scroll_dir` and it scrolls east.
#[test]
fn a_narrower_frame_does_not_scroll_on_a_pointer_from_the_wider_one() {
    let game = crate::Game::new(1);
    let mut m = crate::screen::Machine::new(crate::screen::ScreenId::Battlefield);
    (m.pointer, m.pointer_in) = ((900, 200), true);
    assert_eq!(m.scroll_dir(&game, 960), None);
    assert_eq!(m.scroll_dir(&game, 640), None);
}

/// C300: a battle box and the battle film over a wide field sit where a `Centred` box
/// does, the outcome window drawn there too (`BattlefieldScreen::draw`).
/// Ablation, run: drop `frame` from `BattlefieldScreen` and the field is a centred page.
#[test]
fn the_battle_film_lands_on_the_outcome_window_over_a_wide_field() {
    for fw in [640, 960, 1706] {
        let mut m = crate::screen::Machine::new(crate::screen::ScreenId::Battlefield);
        m.push(crate::screen::ScreenId::Movie(crate::movie::Film::Battle { file: "battle" }));
        let crate::screen::Placement { origins: at, shown: live } = m.placed(fw);
        assert_eq!(at[0], fw - 640, "{fw}: the field's 640 at the right edge");
        assert_eq!(live, (0, fw), "{fw}: the whole frame is the field's");
        assert_eq!(at[1], (fw - 640) / 2, "{fw}: the film where the outcome window is");
    }
}

/// #91: `FUN_004BC346` / `FUN_004BC40D` cap a box's far corner at the field's 80, so a
/// box dragged over the panel reaches the camera's column + 19. The 8-pixel strip is under
/// a quarter tile, so rows still end at + 13.
/// Ablation, run: the far bound `VIEW_COLS` stops it at column + 14.
#[test]
fn a_drag_box_runs_past_the_view_to_the_fields_edge() {
    let mut b = battle();
    b.cam = (30, 30);
    let (_, hi) = b.box_corners((400, 100), (630, 479));
    assert_eq!((hi.0 as i32, hi.1 as i32), (30 + 19, 30 + 13));
}

/// C300: a width change drops the battle's pointer, whose x was in the old width, until it moves or is pressed.
/// Ablation, run: drop `pointer_in = false` from `fit` and the hover reads the old x.
#[test]
fn a_width_change_forgets_the_battles_pointer() {
    let mut b = battle();
    b.fit(853, Ratio::ONE);
    (b.pointer, b.pointer_in) = ((b.wide.x(0) + 240, 200), true);
    b.fit(640, Ratio::ONE);
    assert!(!b.pointer_in);
}

/// #270, #213: input reads the layout the camera draws: at the west limit the field's first pixel is
/// cell 0, and on a wide frame the last line is the field's.
/// Ablation, run: `cell_at` from `self.wide` reads cell 1 at frame x 0 and `view_of` without `foot` leaves line 479 off the field.
#[test]
fn input_follows_the_west_end_and_the_last_line() {
    let mut b = battle();
    b.fit(853, Ratio::ONE);
    b.look_at((0, 0));
    assert_eq!(b.cam.0 + b.wide.first_whole(), 0);
    let left = b.wide.left;
    assert_eq!(b.cell_at(left, 100).0, 0, "the frame's first pixel is cell 0");
    assert_eq!(b.cell_at(left + 31, 100).0, 0);
    assert_eq!(b.cell_at(left + 32, 100).0, 1);
    assert!(b.view().contains(left, 479) && !b.view().contains(left, 480), "the field runs to line 479");
    b.fit(640, Ratio::ONE);
    assert!(!b.view().contains(0, 472), "at 640 the field stops at 472");
}

/// #213: at the south limit the lines under row 79 are the field's edge: no hover, no order.
/// Ablation, run: `view` without the `y1` cut holds the pointer at row 79's last line.
#[test]
fn the_lines_under_the_last_row_are_not_the_field() {
    let mut b = battle();
    b.fit(853, Ratio::ONE);
    b.look_at((40, 79));
    let (left, edge) = (b.wide.left, b.wide.y(DIM as i32 - b.cam.1));
    assert!(edge < 480, "row 79 ends above the frame's last line");
    assert!(b.view().contains(left + 100, edge - 1) && !b.view().contains(left + 100, edge));
    b.look_at((40, 40));
    assert!(b.view().contains(left + 100, 479));
}

/// B322: with the view at the east limit the far column is 84.
/// Ablation, run: `c(hx)` for `hx.clamp(..)` in `box_corners` stops it at 79.
#[test]
fn a_drag_box_over_the_panel_at_the_east_limit_reaches_column_84() {
    let mut b = battle();
    b.cam = (65, 30);
    let (_, hi) = b.box_corners((400, 100), (630, 140));
    assert_eq!(hi.0, 84);
}
