//! C422 `[D]` ours, #638: the county map zoomed out, the near art at [`Ratio::zoomed`] of the
//! window's scale. `Map_SetZoom` (`0x00451FCC`) is asked for `g_mapZoom` 0 and 2 only [V], [`NEAR`] and
//! [`FAR`]; this is the first of them in a finer plane, so its rules stay zoom 0's. Presentation only.

use super::*;
use crate::game::{Assets, Game};
use crate::input::Key;
use crate::screen::nav::{on_the_frame, on_the_map, Nav, UNDER};

impl MapScreen {
    pub(super) fn refit(&mut self, game: &Game, assets: &Assets) {
        let out = Ratio::zoomed(assets.window_scale);
        // C422: the Options row can ask in a fade, which holds the old art; a new window scale applies
        // at once (C424).
        let held = self.holding_art_for_the_dark() && [Ratio::ONE, out].contains(&self.ratio);
        let ratio = match game.prefs.map_zoomed_out {
            _ if held => self.ratio,
            true => out,
            false => Ratio::ONE,
        };
        self.fit_round(assets.frame_w, ratio, Nav::of(game, assets).around());
    }

    pub(super) fn in_plane(&self, x: i32, y: i32) -> (i32, i32) {
        let y = on_the_map(y);
        (self.zoom.ratio.to_plane(x), self.zoom.ratio.to_plane(y))
    }

    pub(super) fn on_map(&self, x: i32, y: i32) -> bool {
        on(self.map_in_frame(), x, y)
    }

    pub(super) fn map_in_frame(&self) -> Clip {
        if self.zoom.ratio == Ratio::ONE {
            return self.map_clip();
        }
        self.whole_area()
    }

    fn whole_area(&self) -> Clip {
        Clip::new(self.left(), self.around.top, self.around.edge, CANVAS_H)
    }

    /// Z and the wheel. `App_WndProc` (`0x004B29BE`) has no wheel arm and no Z arm [V].
    /// Before `Screen_FrameInput`'s shut gate, as the edge scroll is; not in a fade, which holds the old art.
    pub(super) fn zoom_event(&mut self, event: Event, ctx: &mut Ctx) -> bool {
        let out = match event {
            // arm: ours/map-zoom-key key
            Event::KeyDown(Key::Char('Z')) => !ctx.game.prefs.map_zoomed_out,
            // arm: ours/map-zoom-wheel wheel
            Event::Wheel(by) => by < 0,
            _ => return false,
        };
        let smaller = Ratio::zooms(ctx.assets.window_scale);
        if smaller && self.fading.is_none() && self.zoom.id == NEAR.id && ctx.game.prefs.map_zoomed_out != out {
            self.zoom_about_pointer(ctx, out);
        }
        true
    }

    /// The place under the pointer stays there, to the nearest column and pair of rows; off the map,
    /// the view's middle does.
    fn zoom_about_pointer(&mut self, ctx: &mut Ctx, out: bool) {
        let (x, y) = self.pointer;
        // C422: one area for both sizes; a 640 frame's near view stops at 474, `Clip_Vertical` (C305).
        let area = self.whole_area();
        let at = if on(area, x, y) {
            (x, y)
        } else {
            ((area.x0 + self.around.east) / 2, (area.y0 + area.y1) / 2)
        };
        let from_corner = |s: &MapScreen| {
            let (x, y) = s.in_plane(at.0, at.1);
            (x - s.zoom.view_x, y - s.zoom.view_y)
        };
        let (pitch, pair) = (self.zoom.pitch, 2 * self.zoom.row_step);
        let was = from_corner(self);
        let place = (self.view.col * pitch + was.0, self.view.row / 2 * pair + was.1);
        ctx.game.prefs.map_zoomed_out = out;
        self.refit(ctx.game, ctx.assets);
        let now = from_corner(self);
        // C422: a tie goes one way out and the other way in, so out and in again is where it was.
        let nearest = |v: i32, step: i32| (v + (step - i32::from(!out)) / 2).div_euclid(step);
        let view = Viewport::new(2 * nearest(place.1 - now.1, pair), nearest(place.0 - now.0, pitch));
        self.view = view.clamped(&self.zoom);
        let middle = Viewport::new(self.view.row + self.zoom.rows_above(), self.view.col + self.zoom.half_added());
        let middle = middle.clamped(&NEAR);
        (self.orig_row, self.orig_col, self.keep_county) = (middle.row, middle.col, true);
        self.scrolled = true;
    }
}

/// C469: the bar's and the panel's own places are not the map's, wherever those stand.
fn on(area: Clip, x: i32, y: i32) -> bool {
    (y >= UNDER || !on_the_frame(x, y)) && area.contains(x, on_the_map(y))
}
