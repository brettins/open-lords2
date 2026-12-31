//! #169, C307 `[D]` ours: the view's outline on the overview, and a left press held on it
//! moving the view. `Overview_DrawRows` 0x004BC51A outlines it in chequer instead (C192), and
//! `BattleMap_Click` 0x00432443 answers one press, never a held button `[V]`.

use super::super::*;
use l2_sim::terrain::DIM;
use l2_view::scene::Camera;
use crate::input::Rect;

/// The first and last column and row of the cells `cam` draws, a part-column counted, cut to the field.
pub fn view_cells(cam: Camera) -> ((i32, i32), (i32, i32)) {
    let (w, last) = (cam.wide, DIM as i32 - 1);
    let (cx, cy) = (cam.x as i32, cam.y as i32);
    let x = ((cx + w.first()).clamp(0, last), (cx + w.last()).clamp(0, last));
    let y = ((cy + w.first_row()).clamp(0, last), (cy + w.last_drawn_row()).clamp(0, last));
    (x, y)
}

/// The overview's pixels over [`view_cells`].
pub fn view_box(cam: Camera) -> Rect {
    let ((x0, x1), (y0, y1)) = view_cells(cam);
    Rect::new(OVERVIEW.x + x0 * 2, OVERVIEW.y + y0 * 2, (x1 - x0 + 1) * 2, (y1 - y0 + 1) * 2)
}

impl LiveBattle {
    /// A left press at `(x, y)` would look, not order: the one press a pan may follow.
    /// Classic is `BattleMap_Click`'s else-arm; Modern's is `m_overview` unarmed.
    pub fn overview_looks(&self, x: i32, y: i32) -> bool {
        let orders = if self.is_modern() { self.is_armed() } else { self.overview_orders(false) };
        self.mode == Mode::Field && OVERVIEW.contains(x, y) && !orders
    }

    /// The held pointer's cell goes where `look_at` puts a pressed one, so the outline's
    /// middle follows it; off the panel, the nearest cell. Sends nothing.
    pub fn pan_to(&mut self, x: i32, y: i32) -> bool {
        if !self.pan || self.mode != Mode::Field {
            return false;
        }
        let cell = |p: i32, o: i32| (p - o).div_euclid(2).clamp(0, DIM as i32 - 1) as u8;
        let (before, drawn) = (self.cam, self.redraw);
        self.look_at((cell(x, OVERVIEW.x), cell(y, OVERVIEW.y)));
        self.redraw = drawn || self.cam != before;
        self.cam != before
    }
}
