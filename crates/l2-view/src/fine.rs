//! #114, C291 `[D]` ours: the zoomed-out battlefield's plane, [`FINE`] x the frame's
//! pixels, so 32-pixel art drawn at half size keeps every pixel. A frame pixel whose
//! block is `on` presents from `plane`; any later write to it turns it off, as C259's
//! sharp text. Presentation only.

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
        let origin = self.origin * FINE as i32;
        let f = self.fine.as_mut().unwrap();
        f.plane.origin = origin;
        &mut f.plane
    }

    /// C291: the frame keeps each block's top-left pixel for what reads it alone.
    pub fn fine_claim(&mut self, r: Clip) {
        let w = self.width;
        let (x0, x1) = ((r.x0 + self.origin).clamp(0, w as i32) as usize, (r.x1 + self.origin).clamp(0, w as i32) as usize);
        let (y0, y1) = (r.y0.clamp(0, self.height as i32) as usize, r.y1.clamp(0, self.height as i32) as usize);
        let Some(f) = self.fine.as_mut() else { return };
        for y in y0..y1 {
            for x in x0..x1 {
                self.pixels[y * w + x] = f.plane.pixels[y * FINE * w * FINE + x * FINE];
                f.on[y * w + x] = true;
            }
        }
    }

    pub fn has_fine(&self) -> bool {
        self.fine.as_ref().is_some_and(|f| f.on.contains(&true))
    }

    /// #232: `to_rgba_at` at `k` == [`FINE`] with no sharp plane, a row at a time; the area
    /// weights there are a copy. Measured at 960 x 480: 4.2 to 6.6 ms a frame by area.
    pub(crate) fn fine_rows(&self, lut: &[[u8; 4]], k: usize, rgba: &mut [u8]) -> bool {
        let Some(f) = self.fine.as_ref().filter(|_| k == FINE) else { return false };
        let w = self.width;
        for (row, out) in rgba.chunks_exact_mut(w * FINE * 4).enumerate() {
            let y = row / FINE;
            let plane = &f.plane.pixels[row * w * FINE..(row + 1) * w * FINE];
            let (base, on) = (&self.pixels[y * w..(y + 1) * w], &f.on[y * w..(y + 1) * w]);
            for (x, px) in out.chunks_exact_mut(FINE * 4).enumerate() {
                let (a, b) = if on[x] { (plane[x * FINE], plane[x * FINE + 1]) } else { (base[x], base[x]) };
                px[..4].copy_from_slice(&lut[a as usize]);
                px[4..].copy_from_slice(&lut[b as usize]);
            }
        }
        true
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

    fn mixed() -> (Canvas, l2_formats::Palette) {
        let mut c = Canvas::new(6, 4);
        for i in 0..24 {
            c.put(i % 6, i / 6, 100 + i as u8);
        }
        let p = c.fine_plane();
        for i in 0..96 {
            p.put(i % 12, i / 12, i as u8);
        }
        c.fine_claim(Clip::new(1, 0, 5, 3));
        c.put(2, 1, 77);
        (c, l2_formats::Palette::from_entries(std::array::from_fn(|i| [i as u8, 255 - i as u8, 7])))
    }

    /// #232. Ablation: `plane[x * FINE]` for both halves of a block fails the first assert.
    #[test]
    fn the_row_copy_is_the_area_path_at_the_plane_s_own_scale() {
        let (c, pal) = mixed();
        let lut: Vec<[u8; 4]> = (0..=255u8).map(|i| { let [r, g, b] = pal.rgb(i); [r, g, b, 0xff] }).collect();
        let (mut fast, mut area) = (vec![0u8; 12 * 8 * 4], vec![1u8; 12 * 8 * 4]);
        assert!(c.fine_rows(&lut, FINE, &mut fast));
        c.to_rgba_area(&lut, FINE, &mut area);
        assert_eq!(fast, area);
        assert!(!c.fine_rows(&lut, 4, &mut fast), "any other scale is the area path's");
    }

    /// #232: the presenter doubles a [`FINE`] x buffer by nearest; that is the 4 x picture.
    #[test]
    fn the_picture_at_4x_is_the_picture_at_2x_with_each_pixel_doubled() {
        let (c, pal) = mixed();
        let (mut two, mut four) = (vec![0u8; 12 * 8 * 4], vec![0u8; 24 * 16 * 4]);
        c.to_rgba_at(&pal, 2, &mut two);
        c.to_rgba_at(&pal, 4, &mut four);
        for y in 0..16 {
            for x in 0..24 {
                let (a, b) = ((y * 24 + x) * 4, (y / 2 * 12 + x / 2) * 4);
                assert_eq!(four[a..a + 4], two[b..b + 4], "({x}, {y})");
            }
        }
    }
}
