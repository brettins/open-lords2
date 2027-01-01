//! C469 `[D]` ours: the menus, boxes and side panel drawn small over the frame, their pixels sized by
//! [`Ratio::zoomed`] of the window's scale. Each pixel is shown or not by itself, so a torn edge lies on any of
//! the frame's planes at an odd scale too, where [`crate::fine::Fine`]'s whole blocks cannot. Presentation only.

use crate::canvas::{Canvas, Clip};
use crate::fine::{Fine, Ratio};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Small {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
    /// 1 where a pixel of this plane shows, 0 where the frame does.
    pub shown: Vec<u8>,
    /// The frame's blocks that look here at all; a later write to the frame turns its block off.
    pub on: Vec<bool>,
    pub ratio: Ratio,
    /// What the plane's first column lacks, in `1 / den` of its pixels: the right edges are flush.
    pub phase: i32,
}

/// The size of a plane at `r` over a frame `w` x `h`, and [`Small::phase`].
pub fn plane_size(r: Ratio, w: usize, h: usize) -> (i32, i32, i32) {
    let (across, _, phase) = r.axis(w, w as i32);
    (across as i32, r.axis(h, 0).0 as i32, phase)
}

impl Small {
    /// The plane's pixel at `v / of` of the frame's: a column, or with `phase` 0 a row.
    #[inline]
    pub(crate) fn at(ratio: Ratio, phase: i32, v: usize, of: usize) -> usize {
        Fine::at(ratio, phase, v, of)
    }

    /// The frame's blocks under plane pixels `a..b`.
    fn blocks(&self, a: i32, b: i32, phase: i32, limit: usize) -> std::ops::Range<usize> {
        let Ratio { num, den } = self.ratio;
        let from = (a * den - phase).div_euclid(num).max(0) as usize;
        let to = (b * den - phase + num - 1).div_euclid(num).max(0) as usize;
        from.min(limit)..to.min(limit)
    }

    /// The plane's pixels that start in the frame's blocks `a..b`.
    fn starting(&self, a: usize, b: usize, phase: i32, limit: usize) -> std::ops::Range<usize> {
        let Ratio { num, den } = self.ratio;
        let up = |v: usize| (v as i32 * num + phase + den - 1).div_euclid(den) as usize;
        let from = if a == 0 { 0 } else { up(a) };
        from.min(limit)..up(b).min(limit)
    }
}

impl Canvas {
    /// C469: a canvas that notes which of its pixels were drawn, for [`Canvas::small_stamp`].
    pub fn noting(width: usize, height: usize) -> Canvas {
        Canvas { drawn: Some(vec![false; width * height]), ..Canvas::new(width, height) }
    }

    /// C469: the box round what was drawn on a [`Canvas::noting`], in its own coordinates.
    pub fn drawn_box(&self) -> Option<Clip> {
        let drawn = self.drawn.as_ref()?;
        let rows = |y: &usize| drawn[y * self.width..(y + 1) * self.width].contains(&true);
        let (y0, y1) = ((0..self.height).find(rows)?, (0..self.height).rev().find(rows)? + 1);
        let (mut x0, mut x1) = (self.width, 0);
        for row in drawn[y0 * self.width..y1 * self.width].chunks_exact(self.width) {
            x0 = row.iter().position(|&d| d).map_or(x0, |x| x.min(x0));
            x1 = row.iter().rposition(|&d| d).map_or(x1, |x| (x + 1).max(x1));
        }
        let (ox, oy) = (self.origin, self.origin_y);
        Some(Clip::new(x0 as i32 - ox, y0 as i32 - oy, x1 as i32 - ox, y1 as i32 - oy))
    }

    /// Each pixel drawn in `from` of a [`Canvas::noting`], `(x, y, colour)` from its top left.
    fn each_drawn(&self, from: Clip, mut f: impl FnMut(i32, i32, u8)) {
        let Some(drawn) = self.drawn.as_ref() else { return };
        let (x0, y0, x1, y1) = self.clipped(from.x0, from.y0, from.x1, from.y1);
        let (dx, dy) = (from.x0 + self.origin, from.y0 + self.origin_y);
        for y in y0..y1 {
            for x in (x0..x1).filter(|x| drawn[y * self.width + x]) {
                f(x as i32 - dx, y as i32 - dy, self.pixels[y * self.width + x]);
            }
        }
    }

    /// C469: what was drawn in `from` of `art`, small, its top left on the plane's pixel `to`.
    pub fn small_stamp(&mut self, r: Ratio, art: &Canvas, from: Clip, to: (i32, i32)) {
        let (fw, fh) = (self.width, self.height);
        let (w, h, phase) = plane_size(r, fw, fh);
        let (w, h) = (w as usize, h as usize);
        if self.small.as_ref().is_none_or(|s| (s.ratio, s.width, s.height, s.on.len()) != (r, w, h, fw * fh)) {
            let (pixels, shown, on) = (vec![0; w * h], vec![0; w * h], vec![false; fw * fh]);
            self.small = Some(Box::new(Small { width: w, height: h, pixels, shown, on, ratio: r, phase }));
        }
        let s = self.small.as_deref_mut().unwrap();
        // A block not looked at may hold an older picture.
        for by in s.blocks(to.1, to.1 + from.height(), 0, fh) {
            for bx in s.blocks(to.0, to.0 + from.width(), phase, fw) {
                if !s.on[by * fw + bx] {
                    let cols = s.starting(bx, bx + 1, phase, w);
                    for y in s.starting(by, by + 1, 0, h) {
                        s.shown[y * w + cols.start..y * w + cols.end].fill(0);
                    }
                }
            }
        }
        art.each_drawn(from, |x, y, c| {
            let (x, y) = (x + to.0, y + to.1);
            if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
                return;
            }
            let i = y as usize * w + x as usize;
            (s.pixels[i], s.shown[i]) = (c, 1);
            for by in s.blocks(y, y + 1, 0, fh) {
                for bx in s.blocks(x, x + 1, phase, fw) {
                    s.on[by * fw + bx] = true;
                }
            }
        });
    }

    /// C469: what was drawn in `from` of `art`, on the frame itself, its top left at `to`.
    pub fn stamp(&mut self, art: &Canvas, from: Clip, to: (i32, i32)) {
        art.each_drawn(from, |x, y, c| self.put(x + to.0, y + to.1, c));
    }

    pub(crate) fn small_shows(&self) -> bool {
        self.small.as_ref().is_some_and(|s| s.on.contains(&true))
    }

    /// C469: nothing small shows.
    pub fn small_off(&mut self) {
        if let Some(s) = self.small.as_mut() {
            s.on.fill(false);
        }
    }
}

#[cfg(test)]
#[path = "small_tests.rs"]
mod tests;
