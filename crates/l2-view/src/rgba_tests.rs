use super::*;
use crate::fine::Ratio;

/// The rule before #223, one logical pixel at a time: what the rows must equal.
impl Canvas {
    fn per_pixel(&self, palette: &l2_formats::Palette, k: usize, rgba: &mut [u8]) {
        let k = k.max(1);
        let lut: Vec<[u8; 4]> = (0..=255u8).map(|i| { let [r, g, b] = palette.rgb(i); [r, g, b, 0xff] }).collect();
        let (lw, w) = (self.width, self.width * k);
        let (sharp_taps, fine_taps) = (taps(SCALE, k), taps(FINE, k));
        for y in 0..self.height {
            for x in 0..lw {
                let i = y * lw + x;
                let at = |oy: usize, ox: usize| ((y * k + oy) * w + x * k + ox) * 4;
                if let Some(s) = self.sharp.as_ref().filter(|s| s.on[i]) {
                    let src = |sx: usize, sy: usize| lut[s.hi[(y * SCALE + sy) * lw * SCALE + x * SCALE + sx] as usize];
                    area(&sharp_taps, SCALE, src, |oy, ox, c| rgba[at(oy, ox)..at(oy, ox) + 4].copy_from_slice(&c));
                } else if let Some((plane, px, py)) = self.fine_block(i) {
                    let src = |sx: usize, sy: usize| lut[plane.pixels[(py + sy) * plane.width + px + sx] as usize];
                    area(&fine_taps, FINE, src, |oy, ox, c| rgba[at(oy, ox)..at(oy, ox) + 4].copy_from_slice(&c));
                } else {
                    let c = lut[self.pixels[i] as usize];
                    for dy in 0..k {
                        let row = at(dy, 0);
                        for px in rgba[row..row + k * 4].chunks_exact_mut(4) {
                            px.copy_from_slice(&c);
                        }
                    }
                }
            }
        }
    }
}

fn lcg(seed: &mut u64) -> u8 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*seed >> 33) as u8
}

fn palette() -> l2_formats::Palette {
    let mut e = [[0u8; 3]; 256];
    for (i, c) in e.iter_mut().enumerate() {
        *c = [i as u8, (i * 7) as u8, 255 - i as u8];
    }
    l2_formats::Palette::from_entries(e)
}

/// `planes`: 0 art only, 1 sharp, 2 fine, 3 both, with blocks on at random.
fn noisy(w: usize, h: usize, planes: u8, seed: &mut u64) -> Canvas {
    let mut c = Canvas::new(w, h);
    c.pixels.iter_mut().for_each(|p| *p = lcg(seed));
    if planes & 1 != 0 {
        c.enable_sharp();
        let s = c.sharp.as_mut().unwrap();
        s.hi.iter_mut().for_each(|p| *p = lcg(seed));
        s.on.iter_mut().for_each(|o| *o = lcg(seed) < 80);
    }
    if planes & 2 != 0 {
        c.fine_plane().pixels.iter_mut().for_each(|p| *p = lcg(seed));
        let f = c.fine.as_mut().unwrap();
        f.on.iter_mut().for_each(|o| *o = lcg(seed) < 200);
    }
    c
}

/// Ablation, run: `repeat` copying `n - 1` rows leaves the last row of each block unwritten and this fails at k 2.
#[test]
fn the_rows_are_the_per_pixel_picture_at_every_scale() {
    let (pal, mut seed) = (palette(), 223u64);
    for planes in 0..4u8 {
        for k in 1..=6usize {
            let c = noisy(13, 7, planes, &mut seed);
            let mut want = vec![0u8; 13 * 7 * k * k * 4];
            let mut got = vec![1u8; want.len()];
            c.per_pixel(&pal, k, &mut want);
            c.to_rgba_at(&pal, k, &mut got);
            assert_eq!(got, want, "planes {planes} at {k} x");
        }
    }
}

/// Ablation, run: without `take` on the rows, `self.pixels[line]` is indexed past the frame and this panics.
#[test]
fn a_buffer_longer_than_the_frame_is_left_alone_past_it() {
    let (pal, mut seed) = (palette(), 9u64);
    for (w, h, k) in [(13, 7, 2), (960, 480, 1)] {
        let c = noisy(w, h, 2, &mut seed);
        let n = w * h * k * k * 4;
        let mut got = vec![7u8; n + w * k * 4 * k * 3];
        c.to_rgba_at(&pal, k, &mut got);
        let mut want = vec![0u8; n];
        c.per_pixel(&pal, k, &mut want);
        assert!(got[..n] == want[..] && got[n..].iter().all(|&b| b == 7), "{w} x {h} at {k} x");
    }
}

/// Ablation, run: bands that start at `i * rows - 1` shift every band after the first and this fails.
#[test]
fn a_frame_split_across_threads_is_the_same_picture() {
    let (pal, mut seed) = (palette(), 4u64);
    let (w, h, k) = (960, 480, 4);
    assert!(bands(w * h * k * k) > 1 || std::thread::available_parallelism().map_or(1, |n| n.get()) == 1);
    let c = noisy(w, h, 3, &mut seed);
    let mut want = vec![0u8; w * h * k * k * 4];
    let mut got = vec![1u8; want.len()];
    c.per_pixel(&pal, k, &mut want);
    c.to_rgba_at(&pal, k, &mut got);
    assert!(got == want);
}

/// #639: a plane at 3/2, 5/3 or 7/4 of the frame shows each of its pixels as a whole block of the
/// screen's, its logical 0 on the frame's, and none is averaged.
/// Ablation, run: `phase` 0 in `fine_plane_at` moves the blocks off the frame's 0 at an origin of 5.
#[test]
fn a_plane_between_scales_is_shown_in_whole_blocks() {
    let (pal, mut seed) = (palette(), 639u64);
    for (k, den) in [(3usize, 2usize), (5, 3), (7, 4)] {
        for origin in [0usize, 5] {
            let mut c = Canvas::new(17, 12);
            c.origin = origin as i32;
            let plane = c.fine_plane_at(Ratio::zoomed(k as u32));
            plane.pixels.iter_mut().for_each(|p| *p = lcg(&mut seed));
            let plane = plane.clone();
            c.fine_claim_at(Ratio::zoomed(k as u32), crate::canvas::Clip::new(-(origin as i32), 0, 17, 12));
            let mut got = vec![0u8; 17 * k * 12 * k * 4];
            c.to_rgba_at(&pal, k, &mut got);
            for (i, px) in got.chunks_exact(4).enumerate() {
                let (x, y) = ((i % (17 * k)) as i32 - (origin * k) as i32, i / (17 * k));
                let want = plane.pixels[y / den * plane.width + (x.div_euclid(den as i32) + plane.origin) as usize];
                assert_eq!(px[0], want, "{k}/{den} origin {origin}: ({x}, {y})");
            }
        }
    }
}
