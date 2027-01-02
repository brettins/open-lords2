//! `[D]` ours, #223: the frame at `k` x as RGBA, by logical row and across threads.
//! Presentation only. `rgba_tests.rs` holds the per-pixel rule this replaced.

use crate::canvas::Canvas;
use crate::fine::{Fine, FINE};
use crate::sharp::{area, taps, SCALE};
use crate::small::Small;

type Lut = [[u8; 4]; 256];

/// #223: under this many output pixels one thread is quicker than a spawn.
const BAND_PIXELS: usize = 1 << 18;
const MAX_BANDS: usize = 4;

fn bands(pixels: usize) -> usize {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    (pixels / BAND_PIXELS).clamp(1, MAX_BANDS.min(cores))
}

#[inline]
fn put(row: &mut [u8], x: usize, n: usize, c: [u8; 4]) {
    for px in row[x * 4..(x + n) * 4].chunks_exact_mut(4) {
        px.copy_from_slice(&c);
    }
}

/// Row `r` of `band` copied onto the `n` rows after it.
fn repeat(band: &mut [u8], row: usize, r: usize, n: usize) {
    for d in 1..=n {
        band.copy_within(r * row..(r + 1) * row, (r + d) * row);
    }
}

impl Canvas {
    /// The picture at `k` x the logical size. Art is each logical pixel `k` x `k`;
    /// a block that is `on` is its [`SCALE`] x [`SCALE`] patch of `hi`, or C291's
    /// [`FINE`] x `FINE` patch of the fine plane, averaged to `k` x `k`
    /// by area (a copy when `k` is a multiple). #639: [`Canvas::field`] is
    /// sampled nearest, never averaged.
    pub fn to_rgba_at(&self, palette: &l2_formats::Palette, k: usize, rgba: &mut [u8]) {
        let k = k.max(1);
        let mut lut: Lut = [[0, 0, 0, 0xff]; 256];
        for (i, c) in lut.iter_mut().enumerate() {
            c[..3].copy_from_slice(&palette.rgb(i as u8));
        }
        let per_row = self.width * k * 4 * k;
        let n = bands(self.width * self.height * k * k);
        if n <= 1 {
            return self.rows_to_rgba(&lut, k, 0, rgba);
        }
        let rows = self.height.div_ceil(n);
        let lut = &lut;
        std::thread::scope(|s| {
            for (i, out) in rgba.chunks_mut(rows * per_row).enumerate() {
                s.spawn(move || self.rows_to_rgba(lut, k, i * rows, out));
            }
        });
    }

    /// Logical rows from `y0`, as many as `out` holds.
    fn rows_to_rgba(&self, lut: &Lut, k: usize, y0: usize, out: &mut [u8]) {
        let (lw, w) = (self.width, self.width * k);
        let row = w * 4;
        let (sharp_taps, fine_taps) = (taps(SCALE, k), taps(FINE, k));
        // #639: `field`'s column under each of the screen's.
        let field = self.field.as_ref();
        let cols: Vec<usize> = field.map_or(vec![], |f| (0..w).map(|x| Fine::at(f.ratio, f.phase.0, x, k)).collect());
        // C469: over every other plane.
        let small = self.small.as_deref();
        let small_cols: Vec<usize> = small.map_or(vec![], |s| (0..w).map(|x| Small::at(s.ratio, s.phase, x, k)).collect());
        // A multiple of FINE copies the plane, `q` screen pixels a plane pixel.
        let q = if k % FINE == 0 { k / FINE } else { 0 };
        for (dy, band) in out.chunks_exact_mut(row * k).enumerate().take(self.height.saturating_sub(y0)) {
            let y = y0 + dy;
            let line = y * lw..(y + 1) * lw;
            let fine = self.fine.as_ref().filter(|f| f.on[line.clone()].contains(&true));
            let sharp = self.sharp.as_ref().filter(|s| s.on[line.clone()].contains(&true));
            let pixels = &self.pixels[line.clone()];
            match fine {
                Some(f) if q > 0 => {
                    let pw = f.plane.width;
                    for g in 0..FINE {
                        let src = &f.plane.pixels[(y * FINE + g) * pw..][..pw];
                        let (r, on) = (g * q, &f.on[line.clone()]);
                        let out_row = &mut band[r * row..(r + 1) * row];
                        for x in 0..lw {
                            if on[x] {
                                for sx in 0..FINE {
                                    put(out_row, x * k + sx * q, q, lut[src[x * FINE + sx] as usize]);
                                }
                            } else {
                                put(out_row, x * k, k, lut[pixels[x] as usize]);
                            }
                        }
                        repeat(band, row, r, q - 1);
                    }
                }
                _ => {
                    for x in 0..lw {
                        put(&mut band[..row], x * k, k, lut[pixels[x] as usize]);
                    }
                    repeat(band, row, 0, k - 1);
                }
            }
            let at = |oy: usize, ox: usize, x: usize| (oy * w + x * k + ox) * 4;
            if let Some(f) = field.filter(|f| f.on[line.clone()].contains(&true)) {
                for oy in 0..k {
                    let src = &f.plane.pixels[Fine::at(f.ratio, f.phase.1, y * k + oy, k) * f.plane.width..];
                    for x in (0..lw).filter(|&x| f.on[line.start + x]) {
                        (x * k..x * k + k).for_each(|sx| put(&mut band[oy * row..], sx, 1, lut[src[cols[sx]] as usize]));
                    }
                }
            }
            if let Some(f) = fine.filter(|_| q == 0) {
                let pw = f.plane.width;
                for x in (0..lw).filter(|&x| f.on[line.start + x]) {
                    let src = |sx: usize, sy: usize| lut[f.plane.pixels[(y * FINE + sy) * pw + x * FINE + sx] as usize];
                    area(&fine_taps, FINE, src, |oy, ox, c| band[at(oy, ox, x)..][..4].copy_from_slice(&c));
                }
            }
            if let Some(s) = sharp {
                for x in (0..lw).filter(|&x| s.on[line.start + x]) {
                    let src = |sx: usize, sy: usize| lut[s.hi[(y * SCALE + sy) * lw * SCALE + x * SCALE + sx] as usize];
                    area(&sharp_taps, SCALE, src, |oy, ox, c| band[at(oy, ox, x)..][..4].copy_from_slice(&c));
                }
            }
            if let Some(s) = small.filter(|s| s.on[line.clone()].contains(&true)) {
                for oy in 0..k {
                    let from = Small::at(s.ratio, 0, y * k + oy, k) * s.width;
                    let (src, shown) = (&s.pixels[from..from + s.width], &s.shown[from..from + s.width]);
                    for sx in (0..lw).filter(|&x| s.on[line.start + x]).flat_map(|x| x * k..x * k + k) {
                        if shown[small_cols[sx]] != 0 {
                            put(&mut band[oy * row..], sx, 1, lut[src[small_cols[sx]] as usize]);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "rgba_tests.rs"]
mod tests;
