#![allow(unused_imports)]
use super::*;
use super::drawing::*;
use super::helpers::*;

/// One draw in the row pass: a herd's tile, a path step, a unit id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowDraw {
    Herd(usize),
    Step(usize),
    Unit(usize),
}

/// B298 fixed: herds, path balls and units in one lattice-row order, a row's
/// herds under its balls under its units. The original's is `Map_DrawFrame`
/// 0x004050F6 00400000.c:2830-2831, every herd (`FUN_00405602`) before every unit (`FUN_00405487`).
pub fn row_order(game: &crate::game::Game, herds: &[usize], path: &[(u8, u8)]) -> Vec<RowDraw> {
    let cell = |x: u8, y: u8| campaign::tile_to_cell(x as usize, y as usize);
    let mut keyed: Vec<((i32, u8, i32), RowDraw)> = Vec::new();
    for &t in herds {
        let (x, y) = l2_kingdom::map::coords(t);
        let (row, col) = cell(x, y);
        keyed.push(((row, 0, col), RowDraw::Herd(t)));
    }
    for (i, &(x, y)) in path.iter().enumerate() {
        let (row, col) = cell(x, y);
        keyed.push(((row, 1, col), RowDraw::Step(i)));
    }
    for id in units_in_paint_order(game) {
        let Some(u) = game.kingdom.campaign.units.get(id) else { continue };
        let (row, col) = cell(u.x, u.y);
        keyed.push(((row, 2, col), RowDraw::Unit(id)));
    }
    keyed.sort_by_key(|(k, _)| *k);
    keyed.into_iter().map(|(_, d)| d).collect()
}

pub(crate) fn draw_by_row(screen: &MapScreen, canvas: &mut Canvas, ctx: &Ctx, clip: Clip) {
    let path = screen.move_order.as_ref().map_or(&[][..], |sel| &sel.path[..]);
    for d in row_order(ctx.game, &herd_tiles(screen, ctx), path) {
        match d {
            RowDraw::Herd(t) => draw_herd(screen, canvas, ctx, clip, t),
            RowDraw::Step(i) => draw_path_step(screen, canvas, ctx, clip, i),
            RowDraw::Unit(id) => draw_unit(screen, canvas, ctx, clip, id),
        }
    }
}
