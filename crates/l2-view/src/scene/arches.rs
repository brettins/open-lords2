use super::Camera;
use crate::canvas::Canvas;
use crate::sheet::Sheet;
use l2_sim::terrain::{flag, Battlefield, DIM};

/// `FUN_004BD07F` (`0x004BD07F`), which `FUN_004BC142` (`0x004BC142`) calls after
/// `Battle_DrawFiguresAndOverlay` (`0x004BD355`): every cell in view with flag `0x04`, always from slot 0. [V]
pub fn draw_arches(canvas: &mut Canvas, field: &Battlefield, tiles: &Sheet, cam: Camera) {
    let w = cam.wide;
    for row in w.first_row()..=w.last_drawn_row() {
        for col in w.first()..=w.last() {
            let (mx, my) = (cam.x as i32 + col, cam.y as i32 + row);
            if !(0..DIM as i32).contains(&mx) || !(0..DIM as i32).contains(&my) {
                continue;
            }
            let cell = field.at(mx as usize, my as usize);
            if cell.flags & flag::OVER_FIGURES == 0 {
                continue;
            }
            if let Some(frame) = tiles.frame(cell.gfx as usize) {
                canvas.blit_opaque_clipped(&frame, w.x(col), w.y(row), w.clip());
            }
        }
    }
}
