//! `[D]` ours, C466: a page darkened under a question. `[I]` The original greys a page (`FUN_004B1310`,
//! [`crate::canvas::shade_table`]) and darkens none; a grey stone page, greyed, looks the same.

/// Of a page's own brightness, in percent.
pub const LEFT: u32 = 40;

/// Every colour to the palette's nearest to `LEFT` percent of it.
pub fn table(palette: &l2_formats::Palette) -> [u8; 256] {
    between(palette, palette, LEFT)
}

/// Every colour of `from` to `to`'s nearest to `left` percent of it.
pub fn between(from: &l2_formats::Palette, to: &l2_formats::Palette, left: u32) -> [u8; 256] {
    let mut t = [0u8; 256];
    for (i, slot) in t.iter_mut().enumerate().skip(1) {
        let want = from.rgb(i as u8).map(|v| (u32::from(v) * left / 100) as u8);
        *slot = crate::ink::nearest(to, want);
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ablation: `* left / 100`.
    #[test]
    fn each_colour_goes_to_the_nearest_darker_one() {
        let mut six = [0u8; 768];
        for (i, v) in [(1, 60), (2, 24), (3, 10)] {
            six[i * 3..i * 3 + 3].copy_from_slice(&[v; 3]);
        }
        let t = table(&l2_formats::Palette::from_bytes(&six).unwrap());
        assert_eq!((t[0], t[1], t[2]), (0, 2, 3));
    }
}
