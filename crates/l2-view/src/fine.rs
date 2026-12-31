//! #114, C291 `[D]` ours: the zoomed-out battlefield's plane, [`FINE`] x the frame's
//! pixels, so 32-pixel art drawn at half size keeps every pixel. A frame pixel whose
//! block is `on` presents from `plane`; any later write to it turns it off, as C259's
//! sharp text. #276: the bugs page's list is drawn on it too, over [`Canvas::fine_seed`]'s
//! copy of the frame. Presentation only.
//! #639, C424: at an odd window scale of 3 or more the battlefield has a plane of its own at
//! another [`Ratio`] of the frame, so its pixels are still whole screen pixels.

use crate::canvas::{Canvas, Clip};

pub const FINE: usize = 2;

/// #639, C424 `[D]` ours: a plane's pixels to the frame's, `num / den`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ratio {
    pub num: i32,
    pub den: i32,
}

impl Ratio {
    pub const ONE: Ratio = Ratio { num: 1, den: 1 };
    pub const FINE: Ratio = Ratio { num: FINE as i32, den: 1 };

    /// #639: zoomed out at `k` screen pixels to the frame's one, a plane pixel is `k / 2` of
    /// them, rounded up: 3 gives 2 and a plane 3/2 of the frame. At 1 there is no smaller size.
    pub const fn zoomed(k: u32) -> Ratio {
        match k {
            0 | 1 => Ratio::ONE,
            k if k.is_multiple_of(FINE as u32) => Ratio::FINE,
            k => Ratio { num: k as i32, den: k.div_ceil(2) as i32 },
        }
    }

    pub const fn to_plane(self, v: i32) -> i32 {
        (v * self.num).div_euclid(self.den)
    }

    /// [`Ratio::to_plane`], rounded up.
    pub const fn to_plane_up(self, v: i32) -> i32 {
        -((-v * self.num).div_euclid(self.den))
    }

    /// [`Ratio::to_frame`], rounded up, for an exclusive edge.
    pub const fn to_frame_up(self, v: i32) -> i32 {
        -((-v * self.den).div_euclid(self.num))
    }

    pub const fn to_frame(self, v: i32) -> i32 {
        v * self.den / self.num
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fine {
    pub plane: Canvas,
    pub on: Vec<bool>,
    pub ratio: Ratio,
    /// #639: the plane's part-pixel left of and above the frame, in `1 / den` of a plane
    /// pixel, so that its logical 0 stays on the frame's under any origin.
    pub phase: (i32, i32),
}

impl Fine {
    /// The plane's pixel at `v / of` of the frame's pixels, `phase` its axis's.
    #[inline]
    pub(crate) fn at(ratio: Ratio, phase: i32, v: usize, of: usize) -> usize {
        ((v * ratio.num as usize / of) + phase as usize) / ratio.den as usize
    }
}

impl Canvas {
    pub fn fine_plane(&mut self) -> &mut Canvas {
        self.fine_plane_at(Ratio::FINE)
    }

    /// #639: the plane at `r` x the frame's pixels.
    pub fn fine_plane_at(&mut self, r: Ratio) -> &mut Canvas {
        let (origin, origin_y) = (r.to_plane_up(self.origin), r.to_plane_up(self.origin_y));
        let phase = (origin * r.den - self.origin * r.num, origin_y * r.den - self.origin_y * r.num);
        let size = |n: usize, phase: i32| (n * r.num as usize + phase as usize).div_ceil(r.den as usize);
        let (w, h) = (size(self.width, phase.0), size(self.height, phase.1));
        let slot = if r == Ratio::FINE { &mut self.fine } else { &mut self.field };
        if slot.as_ref().is_none_or(|f| f.ratio != r || f.plane.width != w || f.plane.height != h) {
            let on = vec![false; self.width * self.height];
            *slot = Some(Box::new(Fine { plane: Canvas::new(w, h), on, ratio: r, phase }));
        }
        let f = slot.as_mut().unwrap();
        (f.plane.origin, f.plane.origin_y, f.phase) = (origin, origin_y, phase);
        &mut f.plane
    }

    /// C291: the frame keeps each block's top-left pixel for what reads it alone.
    pub fn fine_claim(&mut self, r: Clip) {
        self.fine_claim_at(Ratio::FINE, r);
    }

    /// #639: a block shows from one plane, the last to claim it.
    pub fn fine_claim_at(&mut self, ratio: Ratio, r: Clip) {
        let w = self.width;
        let (x0, y0, x1, y1) = self.clipped(r.x0, r.y0, r.x1, r.y1);
        let (slot, other) = if ratio == Ratio::FINE { (&mut self.fine, &mut self.field) } else { (&mut self.field, &mut self.fine) };
        let Some(f) = slot.as_mut() else { return };
        if x0 >= x1 {
            return;
        }
        for y in y0..y1 {
            let line = &f.plane.pixels[Fine::at(f.ratio, f.phase.1, y, 1) * f.plane.width..];
            for x in x0..x1 {
                self.pixels[y * w + x] = line[Fine::at(f.ratio, f.phase.0, x, 1)];
            }
            f.on[y * w + x0..y * w + x1].fill(true);
            if let Some(o) = other.as_mut() {
                o.on[y * w + x0..y * w + x1].fill(false);
            }
        }
    }

    /// #276 `[D]` ours: the frame's pixels under `r` doubled into the plane, so text drawn
    /// fine keeps the art it sits on.
    pub fn fine_seed(&mut self, r: Clip) {
        self.fine_plane();
        let w = self.width;
        let (x0, y0, x1, y1) = self.clipped(r.x0, r.y0, r.x1, r.y1);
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
        self.fine.iter().chain(&self.field).any(|f| f.on.contains(&true))
    }

    /// #639: the least scale at which the battlefield's plane shows in whole screen pixels.
    pub fn fine_scale(&self) -> usize {
        self.field.as_ref().filter(|f| f.on.contains(&true)).map_or(FINE, |f| f.ratio.num as usize)
    }

    #[inline]
    #[cfg(test)]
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

    /// #639. Ablations, run: `fine_claim_at` without its `other` lines leaves both planes on;
    /// `Ratio::zoomed` giving `FINE` at 1; `to_frame_up` rounding down.
    #[test]
    fn a_page_drawn_fine_over_a_field_between_scales_takes_only_its_own_blocks() {
        assert_eq!([0, 1, 2, 4].map(Ratio::zoomed), [Ratio::ONE, Ratio::ONE, Ratio::FINE, Ratio::FINE]);
        assert_eq!([Ratio::zoomed(3).to_frame(4), Ratio::zoomed(3).to_frame_up(4), Ratio::FINE.to_frame_up(4)], [2, 3, 2]);
        let mut c = Canvas::new(4, 4);
        let p = c.fine_plane_at(Ratio::zoomed(3));
        assert_eq!((p.width, p.height), (6, 6));
        p.clear(9);
        c.fine_claim_at(Ratio::zoomed(3), Clip::new(0, 0, 4, 4));
        c.fine_plane().clear(7);
        c.fine_claim(Clip::new(1, 1, 3, 3));
        let (page, field) = (&c.fine.as_ref().unwrap().on, &c.field.as_ref().unwrap().on);
        assert_eq!(page.iter().filter(|&&b| b).count(), 4);
        assert!(page.iter().zip(field).all(|(p, f)| p != f), "each block is on one plane");
        assert_eq!((c.at(0, 0), c.at(1, 1), c.fine_scale()), (9, 7, 3));
        c.put(0, 0, 3);
        assert!(!c.field.as_ref().unwrap().on[0], "a write covers the field too");
    }

    /// #276. Ablation, run: `fine_seed` writing one pixel of each block, not all four;
    /// `fine_plane` without `origin_y`; `clipped` without it.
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
