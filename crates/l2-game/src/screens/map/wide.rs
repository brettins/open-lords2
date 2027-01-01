//! C282: the campaign map over a frame wider than 640. lords2-hd puts the extra
//! columns left of the original x 0 and keeps the panel at the right edge;
//! facts only, its code is not ours (rule 3).

use super::*;
use l2_view::canvas::HEIGHT;

impl MapScreen {
    /// C282: the zoom, viewport and caches for a frame `fw` wide. The far view's original
    /// 480 columns keep showing what they showed; the near view re-centres, C320.
    /// C422: `ratio` is the near art's.
    pub(crate) fn fit(&mut self, fw: i32, ratio: Ratio) {
        if (fw, ratio) == (self.frame_w, self.ratio) {
            return;
        }
        self.orig_row = self.original_view().row;
        let (old, extra) = (Frame::wide_origin(self.frame_w), Frame::wide_origin(fw));
        let moved = |z: Zoom| z.widened(old).shift(&z) - z.widened(extra).shift(&z);
        let base = self.zoom.base();
        let near = NEAR.reduced(extra, ratio);
        if base.id == NEAR.id {
            self.zoom = near;
            self.view = self.centred_view(&near, self.orig_row);
        } else {
            self.zoom = base.widened(extra);
            self.view = Viewport::new(self.view.row, self.view.col + moved(base)).clamped(&self.zoom);
        }
        self.saved = self.centred_view(&near, self.orig_row);
        (self.frame_w, self.ratio) = (fw, ratio);
        self.lay_planes();
    }

    pub(super) fn lay_planes(&mut self) {
        self.base = self.zoom.ratio.canvas(self.frame_w as usize, HEIGHT, Frame::wide_origin(self.frame_w));
        self.tags = Tags::new(self.base.width, self.base.height);
        self.tags.origin = self.base.origin;
        self.built = None;
        self.painted = None;
    }

    /// C314 [D]: the view the original would have. `Map_ClampScroll` (`0x00429B1D`) holds its
    /// column to 0..=56 [V]; a widened view's is held to `64 - cols`.
    pub(super) fn original_view(&self) -> Viewport {
        let near = self.zoom.id == NEAR.id && self.zoom.ratio == Ratio::ONE;
        Viewport::new(if near { self.view.row } else { self.orig_row }, self.orig_col)
    }

    /// C320 [D], #345: the view that draws the original's 8 columns at `orig_col` in the middle of `zoom`'s
    /// columns, where a village click puts them (`Viewport::centred_on_cell`).
    pub(super) fn centred_view(&self, zoom: &Zoom, row: i32) -> Viewport {
        Viewport::new(row - zoom.rows_above(), self.orig_col - zoom.half_added()).clamped(zoom)
    }

    /// C282: the frame's left edge, 0 at 640 wide.
    pub(crate) fn left(&self) -> i32 {
        -Frame::wide_origin(self.frame_w)
    }
}
