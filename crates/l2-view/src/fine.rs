//! #114, C291 `[D]` ours: the zoomed-out battlefield's plane, [`FINE`] x the frame's
//! pixels, so 32-pixel art drawn at half size keeps every pixel. A frame pixel whose
//! block is `on` presents from `plane`; any later write to it turns it off, as C259's
//! sharp text. #276: the bugs page's list is drawn on it too, over [`Canvas::fine_seed`]'s
//! copy of the frame. Presentation only.

use crate::canvas::{Canvas, Clip};

pub const FINE: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fine {
    pub plane: Canvas,
    pub on: Vec<bool>,
}

impl Canvas {
    pub fn fine_plane(&mut self) -> &mut Canvas {
        let (w, h) = (self.width * FINE, self.height * FINE);
        if self.fine.as_ref().is_none_or(|f| f.plane.width != w || f.plane.height != h) {
            self.fine = Some(Box::new(Fine { plane: Canvas::new(w, h), on: vec![false; self.width * self.height] }));
        }
        let (origin, origin_y) = (self.origin * FINE as i32, self.origin_y * FINE as i32);
        let f = self.fine.as_mut().unwrap();
        (f.plane.origin, f.plane.origin_y) = (origin, origin_y);
        &mut f.plane
    }

    /// `r` in the frame's own columns and rows, clamped to it.
    fn fine_span(&self, r: Clip) -> (usize, usize, usize, usize) {
        let (w, h) = (self.width as i32, self.height as i32);
        let col = |x: i32| (x + self.origin).clamp(0, w) as usize;
        let row = |y: i32| (y + self.origin_y).clamp(0, h) as usize;
        (col(r.x0), col(r.x1), row(r.y0), row(r.y1))
    }

    /// C291: the frame keeps each block's top-left pixel for what reads it alone.
    pub fn fine_claim(&mut self, r: Clip) {
        let w = self.width;
        let (x0, x1, y0, y1) = self.fine_span(r);
        let Some(f) = self.fine.as_mut() else { return };
        for y in y0..y1 {
            for x in x0..x1 {
                self.pixels[y * w + x] = f.plane.pixels[y * FINE * w * FINE + x * FINE];
                f.on[y * w + x] = true;
            }
        }
    }

    /// #276 `[D]` ours: the frame's pixels under `r` doubled into the plane, so text drawn
    /// fine keeps the art it sits on.
    pub fn fine_seed(&mut self, r: Clip) {
        self.fine_plane();
        let w = self.width;
        let (x0, x1, y0, y1) = self.fine_span(r);
        let Some(f) = self.fine.as_mut() else { return };
        for y in y0..y1 {
            for x in x0..x1 {
                let c = self.pixels[y * w + x];
                for d in 0..FINE {
                    let at = (y * FINE + d) * w * FINE + x * FINE;
                    f.plane.pixels[at..at + FINE].fill(c);
                }
            }
        }
    }

    pub fn has_fine(&self) -> bool {
        self.fine.as_ref().is_some_and(|f| f.on.contains(&true))
    }

    #[inline]
    pub(crate) fn fine_block(&self, i: usize) -> Option<(&Canvas, usize, usize)> {
        let f = self.fine.as_ref().filter(|f| f.on[i])?;
        Some((&f.plane, (i % self.width) * FINE, (i / self.width) * FINE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ablation, run: `fine_claim` without `on` presents the frame's sample, not the plane.
    #[test]
    fn a_claimed_block_presents_the_plane_until_something_is_drawn_over_it() {
        let mut c = Canvas::new(4, 4);
        c.clear(5);
        let p = c.fine_plane();
        p.clear(9);
        p.put(3, 2, 7);
        c.fine_claim(Clip::new(0, 0, 2, 2));
        assert!(c.has_fine());
        assert_eq!(c.at(1, 1), 9, "the frame holds the block's top-left");
        assert_eq!(c.at(3, 3), 5, "outside the claim the frame is untouched");
        let mut rgba = vec![0u8; 8 * 8 * 4];
        let pal = l2_formats::Palette::from_entries(std::array::from_fn(|i| [i as u8, 0, 0]));
        c.to_rgba_at(&pal, 2, &mut rgba);
        assert_eq!(rgba[(2 * 8 + 3) * 4], 7, "at 2x a block is the plane, pixel for pixel");
        c.put(1, 1, 3);
        c.to_rgba_at(&pal, 2, &mut rgba);
        assert_eq!(rgba[(2 * 8 + 3) * 4], 3, "a write over the field covers the plane");
        c.clear(0);
        assert!(!c.has_fine());
    }

    /// #276. Ablation, run: `fine_seed` writing one pixel of each block, not all four;
    /// `fine_span` or `fine_plane` without `origin_y`.
    #[test]
    fn a_seeded_block_is_the_frames_pixel_doubled_under_a_lift() {
        let mut c = Canvas::new(4, 6);
        c.clear(5);
        c.origin_y = 2;
        c.put(1, 2, 8);
        c.fine_seed(Clip::new(0, 0, 4, 4));
        let p = c.fine_plane();
        assert_eq!([p.at(2, 4), p.at(3, 4), p.at(2, 5), p.at(3, 5)], [8; 4]);
        assert_eq!(p.at(4, 4), 5);
        assert!(!c.has_fine(), "a seed alone claims nothing");
        c.fine_claim(Clip::new(0, 0, 4, 4));
        let on = &c.fine.as_ref().unwrap().on;
        assert!(!on[4] && on[2 * 4] && on[5 * 4 + 3], "the claim is the lifted rows 2..6");
    }
}
