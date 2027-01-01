//! Part of a frame at a smaller size, issue 205: each pixel the mean of the art under it, in the
//! palette's nearest colour. `[I]` ours: `FUN_004238B8` blits its plates unscaled.

use l2_formats::{DecodedFrame, Palette};

/// Source cells under `[at, at + 1)` of `to` across `from`, with their weights in `1 / to`.
fn span(at: usize, from: usize, to: usize) -> impl Iterator<Item = (usize, u32)> {
    let (a, b) = (at * from, (at + 1) * from);
    (a / to..b.div_ceil(to)).map(move |i| (i, (b.min((i + 1) * to) - a.max(i * to)) as u32))
}

/// For each pixel of `to`, row by row, the weighted sum of `rgb` over the part of `from` under it, and the total weight.
pub fn sums(from: (usize, usize), to: (usize, usize), rgb: impl Fn(usize, usize) -> [u8; 3]) -> impl Iterator<Item = ([u32; 3], u32)> {
    (0..to.0 * to.1).map(move |i| {
        let (mut sum, mut n) = ([0u32; 3], 0);
        for (sy, wy) in span(i / to.0, from.1, to.1) {
            for (sx, wx) in span(i % to.0, from.0, to.0) {
                let rgb = rgb(sx, sy);
                (0..3).for_each(|c| sum[c] += rgb[c] as u32 * wx * wy);
                n += wx * wy;
            }
        }
        (sum, n)
    })
}

/// The `(x, y, w, h)` part of `src` at size `to`, row by row.
pub fn area(src: &DecodedFrame, part: (usize, usize, usize, usize), palette: &Palette, to: (usize, usize)) -> Vec<u8> {
    let (px, py, pw, ph) = part;
    let at = |x: usize, y: usize| src.indices[(py + y) * src.width as usize + px + x];
    if (pw, ph) == to {
        return (0..pw * ph).map(|i| at(i % pw, i / pw)).collect();
    }
    sums((pw, ph), to, |x, y| palette.rgb(at(x, y)))
        .map(|(sum, n)| crate::ink::nearest(palette, sum.map(|s| ((s + n / 2) / n) as u8)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ablate the weights in `span` (all 1): the split middle column counts whole on both sides.
    /// Ablate `px + x`: the part starts at the frame's left edge.
    #[test]
    fn a_part_is_averaged_by_the_area_under_each_pixel() {
        let mut six = [0u8; 768];
        (0..64).for_each(|i| six[i * 3..i * 3 + 3].fill(i as u8));
        let palette = Palette::from_bytes(&six).unwrap();
        let indices = [63, 0, 0, 30, 60, 60].repeat(2);
        let src = DecodedFrame { width: 6, height: 2, indices, opaque: vec![true; 12] };
        // 2.5 columns each: (0 + 0 + 30 / 2) / 2.5 = 6, (30 / 2 + 60 + 60) / 2.5 = 54.
        assert_eq!(area(&src, (1, 0, 5, 2), &palette, (2, 1)), [6, 54]);
        assert_eq!(area(&src, (1, 0, 5, 1), &palette, (5, 1)), [0, 0, 30, 60, 60], "same size, same pixels");
    }
}
