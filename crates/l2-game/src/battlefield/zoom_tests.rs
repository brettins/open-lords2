//! C291: the zoomed-out battlefield's camera and hit tests.

use super::*;
use l2_view::fine::Ratio;
use l2_sim::terrain::DIM;

fn battle() -> LiveBattle {
    let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
    let army = |owner| l2_sim::runner::Army { troops: &[(l2_sim::Troop::Peasants, 8u16)], owner, human: true };
    let runner = l2_sim::runner::BattleRunner::deploy_armies(field, 0x5EED, army(1), army(2));
    LiveBattle::new(runner, 0, 0, 0, None, 1, 1)
}

/// `FUN_004BC2A5` / `FUN_004BC2C5` at `DAT_004E656C == 0x10`: `(px − origin) / 16`
/// from the frame pixel the camera's cell starts at.
/// Ablation, run: `cell_at` without `scale.to_plane` reads 32-pixel cells.
#[test]
fn zoomed_out_a_click_finds_its_cell_by_the_originals_16_pixel_division() {
    for fw in [640, 853] {
        let mut b = battle();
        b.cam = (30, 30);
        b.fit(fw, Ratio::FINE);
        let w = b.wide;
        let (ox, oy) = (w.x(0) / 2, w.y(0) / 2);
        for y in (w.top / 2..(w.top + w.rows * 32) / 2).step_by(3) {
            for x in (w.frame_left()..480).step_by(5) {
                let want = (b.cam.0 + (x - ox).div_euclid(16), b.cam.1 + (y - oy).div_euclid(16));
                let got = b.cell_at(x, y);
                assert_eq!((got.0 as i32, got.1 as i32), want, "{fw}: ({x}, {y})");
            }
        }
    }
}

/// `FUN_004BC2E5` / `FUN_004BC346` at 16: a quarter tile is 4 pixels, so the near
/// corner rounds up from 12 into a cell and the far corner down under 4.
/// Ablation, run: `box_corners` without the scale snaps to other cells.
#[test]
fn zoomed_out_a_drag_box_snaps_with_a_quarter_of_a_16_pixel_cell() {
    let mut b = battle();
    b.cam = (30, 30);
    b.fit(640, Ratio::FINE);
    let (ox, oy) = (b.wide.x(0) / 2, b.wide.y(0) / 2);
    let cell = |x: i32, y: i32| (b.cam.0 + x, b.cam.1 + y);
    let corners = |a: (i32, i32), z: (i32, i32)| {
        let (lo, hi) = b.box_corners(a, z);
        ((lo.0 as i32, lo.1 as i32), (hi.0 as i32, hi.1 as i32))
    };
    assert_eq!(corners((ox + 11, oy + 11), (ox + 16 + 4, oy + 16 + 4)), (cell(0, 0), cell(1, 1)));
    assert_eq!(corners((ox + 12, oy + 12), (ox + 16 + 3, oy + 16 + 3)), (cell(1, 1), cell(0, 0)));
}

/// C291: zooming keeps the camera's window in the middle of the view, so the cell
/// under the centre of the 15 x 14 window is under the centre of the zoomed-out one.
/// Ablation, run: `Wide::span`'s `drop` 0 moves the window out of the middle.
#[test]
fn zooming_out_keeps_the_middle_cell_in_the_middle() {
    let mut b = battle();
    b.cam = (30, 30);
    b.fit(640, Ratio::ONE);
    let middle = b.cell_at(240, 24 + 224);
    b.fit(640, Ratio::FINE);
    assert_eq!(b.cam, (30, 30));
    let w = b.wide;
    let centre = ((w.left + w.right) / 4, (w.top + w.rows * 16) / 2);
    let c = b.cell_at(centre.0, centre.1);
    assert!((c.0 as i32 - middle.0 as i32).abs() <= 1 && c.1 == middle.1, "{c:?} against {middle:?}");
}

/// C291: zoomed out at a map edge, the camera is clamped so row 0 and cell 0 are
/// the first drawn, and coming back keeps the window it was clamped to.
/// Ablation, run: `Wide::camera` without `first_row` lets the view show seven rows above the map.
#[test]
fn zoomed_out_the_view_stays_on_the_map() {
    let mut b = battle();
    b.cam = (0, 0);
    b.fit(640, Ratio::FINE);
    assert_eq!(b.cam.1 + b.wide.first_row(), 0);
    assert_eq!(b.cam.0 as i32 + b.wide.first_whole(), 0);
    b.cam = (99, 99);
    b.clamp_cam();
    assert_eq!(b.cam.1 + b.wide.last_row(), DIM as i32 - 1);
    b.fit(640, Ratio::ONE);
    assert!(b.cam.1 + 13 < DIM as i32);
}

/// C291: the zoom is not a resize; a pointer resting on the field still counts.
/// Ablation, run: `fit`'s `pointer_in &= !resized` as `= false` drops it.
#[test]
fn zooming_keeps_the_pointer_and_drops_a_drag() {
    let mut b = battle();
    b.fit(640, Ratio::ONE);
    (b.pointer, b.pointer_in) = ((200, 200), true);
    b.mode = Mode::Drag;
    b.drag = Some(Drag { anchor_cell: (3, 3), anchor_px: (100, 100), px: (200, 200) });
    b.fit(640, Ratio::FINE);
    assert!(b.pointer_in);
    assert_eq!((b.mode, b.drag.is_none()), (Mode::Field, true));
}

/// C291: past a 1440 frame zoomed out the 80 cells sit centred with bare columns
/// either side, and a pointer there is off the field.
/// Ablation, run: `view` as `view_of(self.wide)` hovers cell 0 from the bare strip.
#[test]
fn zoomed_out_past_the_map_the_bare_columns_are_not_field() {
    let mut b = battle();
    b.fit(1706, Ratio::FINE);
    let v = b.view();
    assert!(v.x > b.wide.frame_left() && v.x + v.w < 480, "{v:?}");
    assert_eq!(b.cell_at(v.x, 300).0, 0);
    assert_eq!(b.cell_at(v.x + v.w - 1, 300).0 as usize, DIM - 1);
    (b.pointer, b.pointer_in) = ((v.x - 4, 300), true);
    b.update_hover();
    assert!(!b.hover.on_field);
    b.fit(1706, Ratio::ONE);
    assert_eq!(b.view().x, b.wide.frame_left(), "zoomed in the field is all cells");
}

/// C291: a zoom keeps a field edge the view showed. Zoomed out at the top the camera
/// sits seven rows down, and zooming back in returns to row 0, moved or not.
/// Ablation, run: drop the `top != bottom` arm of `zoom_to` and the round trip lands on row 7.
#[test]
fn a_zoom_keeps_the_field_edge_the_view_showed() {
    let mut b = battle();
    b.cam = (30, 0);
    b.fit(640, Ratio::ONE);
    b.fit(640, Ratio::FINE);
    assert_eq!(b.cam, (30, 7));
    b.fit(640, Ratio::ONE);
    assert_eq!(b.cam, (30, 0));
    b.fit(640, Ratio::FINE);
    b.cam.0 += 1;
    b.fit(640, Ratio::ONE);
    assert_eq!(b.cam, (31, 0), "moved across, still at the top edge");
}

/// C291: the cell under the pointer stays under it across a zoom, both ways, and
/// beats the field edge a zoomed-out view shows.
/// Ablation, run: the edge arms without `!pointed` zoom in to row 0 under a pointer on row 20.
#[test]
fn a_zoom_keeps_the_cell_under_the_pointer() {
    for cam in [(30, 30), (30, 7)] {
        let mut b = battle();
        b.cam = cam;
        b.fit(640, Ratio::FINE);
        let w = b.wide;
        let p = ((w.x(0) + 32 * 4) / 2 + 3, (w.y(13) + 5) / 2);
        (b.pointer, b.pointer_in) = (p, true);
        let cell = b.cell_at(p.0, p.1);
        b.fit(640, Ratio::ONE);
        assert_eq!(b.cell_at(p.0, p.1), cell, "{cam:?}: in");
        b.fit(640, Ratio::FINE);
        assert_eq!(b.cell_at(p.0, p.1), cell, "{cam:?}: out again");
    }
}

/// C291: `Map_ScrollStep`'s one-cell step is 32 frame pixels; zoomed out it is two cells.
/// Ablation, run: without the scale the zoomed-out view scrolls one cell a step.
#[test]
fn zoomed_out_an_edge_scroll_step_is_two_cells() {
    let mut b = battle();
    b.cam = (30, 30);
    b.fit(640, Ratio::FINE);
    assert!(b.edge_scroll(Some(l2_view::campaign::Dir::N), 100));
    assert_eq!(b.cam, (30, 28));
}

/// #639: at 3 screen pixels to the frame's one a cell is 64 of the screen's, and a frame pixel
/// is in the cell its first screen pixel shows.
/// Ablation, run: `cell_at` multiplying by `num` alone.
#[test]
fn at_three_to_one_a_click_finds_the_cell_drawn_under_it() {
    let mut b = battle();
    b.cam = (30, 30);
    b.fit(853, Ratio::zoomed(3));
    let w = b.wide;
    for y in 24..470 {
        for x in (w.frame_left()..480).step_by(3) {
            let got = b.cell_at(x, y);
            let (sx, sy) = (w.x(got.0 as i32 - b.cam.0) * 2, w.y(got.1 as i32 - b.cam.1) * 2);
            assert!((sx..sx + 64).contains(&(x * 3)) && (sy..sy + 64).contains(&(y * 3)), "({x}, {y}): {got:?}");
        }
    }
    b.edge_scroll(Some(l2_view::campaign::Dir::E), 100);
    assert_eq!(b.cam, (32, 30), "an edge step is two cells");
}
