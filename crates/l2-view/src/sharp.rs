//! C259's sharp text: a plane at [`SCALE`] x beside the 640 x 480 one. A logical
//! pixel whose block is `on` presents from `hi`; any later write to it turns it
//! off, so whatever is drawn over text covers it. Presentation only.

use crate::canvas::Canvas;

pub const SCALE: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sharp {
    pub hi: Vec<u8>,
    pub on: Vec<bool>,
}

impl Canvas {
    pub fn enable_sharp(&mut self) {
        let (w, h) = (self.width, self.height);
        self.sharp = Some(Box::new(Sharp { hi: vec![0; w * h * SCALE * SCALE], on: vec![false; w * h] }));
    }

    pub fn is_sharp(&self) -> bool {
        self.sharp.is_some()
    }

    pub(crate) fn clipped(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> (usize, usize, usize, usize) {
        let cx = |v: i32| (v + self.origin).clamp(0, self.width as i32) as usize;
        let cy = |v: i32| (v + self.origin_y).clamp(0, self.height as i32) as usize;
        (cx(x0), cy(y0), cx(x1), cy(y1))
    }

    /// Every block in the rect not already `on` takes its logical pixel, tripled.
    pub fn sharp_seed(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let (x0, y0, x1, y1) = self.clipped(x0, y0, x1, y1);
        let w = self.width;
        let Some(s) = self.sharp.as_mut() else { return };
        for y in y0..y1 {
            for x in x0..x1 {
                if s.on[y * w + x] {
                    continue;
                }
                let v = self.pixels[y * w + x];
                for dy in 0..SCALE {
                    let row = (y * SCALE + dy) * w * SCALE + x * SCALE;
                    s.hi[row..row + SCALE].fill(v);
                }
            }
        }
    }

    pub fn sharp_claim(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let (x0, y0, x1, y1) = self.clipped(x0, y0, x1, y1);
        let w = self.width;
        let Some(s) = self.sharp.as_mut() else { return };
        for y in y0..y1 {
            s.on[y * w + x0..y * w + x1].fill(true);
            if let Some(small) = self.small.as_mut() {
                small.on[y * w + x0..y * w + x1].fill(false);
            }
        }
    }

    /// One physical pixel, where its block is `on`.
    pub fn sharp_set(&mut self, px: i32, py: i32, index: u8) {
        let w = self.width;
        let (pw, ph) = ((w * SCALE) as i32, (self.height * SCALE) as i32);
        let (px, py) = (px + self.origin * SCALE as i32, py + self.origin_y * SCALE as i32);
        let Some(s) = self.sharp.as_mut() else { return };
        if px < 0 || py < 0 || px >= pw || py >= ph {
            return;
        }
        let (px, py) = (px as usize, py as usize);
        if s.on[(py / SCALE) * w + px / SCALE] {
            s.hi[py * w * SCALE + px] = index;
        }
    }

    /// Every plane's blocks that show in place of the frame's pixels.
    fn covers(&mut self) -> impl Iterator<Item = &mut Vec<bool>> {
        let fine = self.fine.iter_mut().chain(&mut self.field).map(|f| &mut f.on);
        self.sharp.iter_mut().map(|s| &mut s.on).chain(fine).chain(self.small.iter_mut().map(|s| &mut s.on))
    }

    #[inline]
    pub(crate) fn touch(&mut self, i: usize) {
        self.covers().for_each(|on| on[i] = false);
        if let Some(d) = self.drawn.as_mut() {
            d[i] = true;
        }
    }

    /// [`Canvas::touch`] for `n` pixels from `i`.
    pub(crate) fn touch_run(&mut self, i: usize, n: usize) {
        self.covers().for_each(|on| on[i..i + n].fill(false));
        if let Some(d) = self.drawn.as_mut() {
            d[i..i + n].fill(true);
        }
    }

    /// [`Canvas::touch`] for the pixels from `i` that `opaque` marks.
    pub(crate) fn touch_masked(&mut self, i: usize, opaque: &[bool]) {
        let run = i..i + opaque.len();
        self.covers().for_each(|on| on[run.clone()].iter_mut().zip(opaque).for_each(|(on, &o)| *on &= !o));
        if let Some(d) = self.drawn.as_mut() {
            d[run].iter_mut().zip(opaque).for_each(|(d, &o)| *d |= o);
        }
    }

    /// The plane copied from `other`, and every block off.
    pub fn copy_plane(&mut self, other: &Canvas) {
        self.pixels.copy_from_slice(&other.pixels);
        self.covers().for_each(|on| on.fill(false));
    }

    /// The physical index at (px, py) of a [`SCALE`] x picture.
    #[cfg(test)]
    fn physical(&self, px: usize, py: usize) -> u8 {
        let (x, y) = (px / SCALE, py / SCALE);
        let i = y * self.width + x;
        match &self.sharp {
            Some(s) if s.on[i] => s.hi[py * self.width * SCALE + px],
            _ => self.pixels[i],
        }
    }
}

/// C259's area weights, for any plane scale `s` (C291's is 2).
pub(crate) fn taps(s: usize, k: usize) -> Vec<Vec<(usize, u32)>> {
    (0..k)
        .map(|o| {
            let (a, b) = (s * o, s * o + s);
            (a / k..b.div_ceil(k).min(s)).map(|j| (j, (b.min(k * j + k) - a.max(k * j)) as u32)).collect()
        })
        .collect()
}

pub(crate) fn area(taps: &[Vec<(usize, u32)>], s: usize, src: impl Fn(usize, usize) -> [u8; 4], mut put: impl FnMut(usize, usize, [u8; 4])) {
    let n = (s * s) as u32;
    for (oy, ys) in taps.iter().enumerate() {
        for (ox, xs) in taps.iter().enumerate() {
            let mut acc = [0u32; 3];
            for &(sy, wy) in ys {
                for &(sx, wx) in xs {
                    let c = src(sx, sy);
                    for ch in 0..3 {
                        acc[ch] += c[ch] as u32 * wx * wy;
                    }
                }
            }
            put(oy, ox, [(acc[0] / n) as u8, (acc[1] / n) as u8, (acc[2] / n) as u8, 0xff]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_write_over_claimed_text_turns_its_block_off() {
        let mut c = Canvas::new(4, 4);
        c.enable_sharp();
        c.clear(5);
        c.sharp_seed(0, 0, 4, 4);
        c.sharp_claim(0, 0, 4, 4);
        c.sharp_set(4, 4, 9);
        assert_eq!(c.physical(4, 4), 9);
        c.set(1, 1, 7);
        assert_eq!(c.physical(4, 4), 7, "the overlay must cover the sharp text");
        assert_eq!(c.physical(0, 0), 5);
    }
}
