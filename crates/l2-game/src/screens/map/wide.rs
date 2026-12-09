//! C282: the campaign map over a frame wider than 640. lords2-hd puts the extra
//! columns left of the original x 0 and keeps the panel at the right edge;
//! facts only, its code is not ours (rule 3).

use super::*;
use l2_view::canvas::HEIGHT;

impl MapScreen {
    /// C282: the zoom, viewport and caches for a frame `fw` wide. The original
    /// 480 columns keep showing what they showed; the new ones are to their left.
    pub(crate) fn fit(&mut self, fw: i32) {
        if fw == self.frame_w {
            return;
        }
        let (old, extra) = (Frame::wide_origin(self.frame_w), Frame::wide_origin(fw));
        let moved = |z: Zoom| z.widened(old).shift(&z) - z.widened(extra).shift(&z);
        let base = self.zoom.base();
        self.zoom = base.widened(extra);
        self.view = Viewport::new(self.view.row, self.view.col + moved(base)).clamped(&self.zoom);
        let near = NEAR.widened(extra);
        self.saved = Viewport::new(self.saved.row, self.saved.col + moved(NEAR)).clamped(&near);
        self.base = Canvas::new(fw as usize, HEIGHT);
        self.base.origin = extra;
        self.tags = Tags::new(fw as usize, HEIGHT);
        self.tags.origin = extra;
        self.built = None;
        self.frame_w = fw;
    }

    /// C282: the frame's left edge, 0 at 640 wide.
    pub(crate) fn left(&self) -> i32 {
        -Frame::wide_origin(self.frame_w)
    }
}
