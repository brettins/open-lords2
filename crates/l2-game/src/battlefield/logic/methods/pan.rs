//! The cells the view draws, which `Overview_DrawRows` 0x004BC51A outlines (C192), and, `[D]` ours, #169, C307, a left
//! press held on the overview moving the view: `BattleMap_Click` 0x00432443 answers one press, never a
//! held button `[V]`.

use super::super::*;
use l2_sim::terrain::DIM;
use l2_view::scene::Camera;

/// The first and last column and row of the cells `cam` draws, a part-column counted, cut to the field.
pub fn view_cells(cam: Camera) -> ((i32, i32), (i32, i32)) {
    let (w, last) = (cam.wide, DIM as i32 - 1);
    let (cx, cy) = (cam.x as i32, cam.y as i32);
    let x = ((cx + w.first()).clamp(0, last), (cx + w.last()).clamp(0, last));
    let y = ((cy + w.first_row()).clamp(0, last), (cy + w.last_drawn_row()).clamp(0, last));
    (x, y)
}

impl LiveBattle {
    /// A left press at `(x, y)` is held and moves the view: Modern's `m_overview` unarmed, [D] C307.
    /// Classic has no drag, as the original [V] (C467).
    pub fn overview_holds(&self, x: i32, y: i32) -> bool {
        self.mode == Mode::Field && OVERVIEW.contains(x, y) && self.is_modern() && !self.is_armed()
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
