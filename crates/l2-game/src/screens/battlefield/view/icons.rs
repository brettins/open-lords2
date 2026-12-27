//! The Modern scheme's icons, one a held man (C272, issue 205). `[I]` ours: the plate is
//! `FUN_004238B8`'s; the number is `FUN_004239D5`'s, set to the right edge; the marker is the man's
//! own on the field (`FUN_004BE070` 0x004BE070).

use super::drawing::selection_marker;
use crate::battlefield::{BannerLayout, LiveBattle, BANNERS_FEW};
use crate::shell::{font, Pen};
use l2_formats::{DecodedFrame, Palette};
use l2_view::{scene::Ground, sheet::Sheet, shrink, Canvas};

const TROOPS: usize = 11;
/// The strength marker's 5 rows (`Misc_bat` 0x2E, 18 x 5) and the plate's edge.
const FOOT: usize = 6;
/// Up to here an icon has the original's empty top, for its number.
const NUMBERED: usize = 20;

/// The `large` plate at `(w, h)`. With no number to make room for, the weapon fills what is over the
/// marker, in its own proportions. The art starts at row 14 of 50 (the tower's), so the empty top is what goes.
fn plate(large: &DecodedFrame, (w, h): (usize, usize), numbered: bool, palette: &Palette) -> DecodedFrame {
    let (sw, sh) = (large.width as usize, large.height as usize);
    if (w, h) == (sw, sh) {
        return large.clone();
    }
    let (top_left, bottom_right) = (large.indices[0], large.indices[sw * sh - 1]);
    let room = (w - 2, if numbered { h - 2 } else { h - 1 - FOOT });
    let (iw, ih) = (sw - 2, sh - 2);
    let part = if iw * room.1 <= ih * room.0 {
        let ph = (iw * room.1).div_ceil(room.0);
        (1, 1 + ih - ph, iw, ph)
    } else {
        (1, 1, ih * room.0 / room.1, ih)
    };
    let art = shrink::area(large, part, palette, room);
    // The rows behind the marker: the stone at the top of the plate.
    let stone = shrink::area(large, (1, 1, iw, 2), palette, (room.0, 1));
    let mut indices = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            indices.push(match (x, y) {
                (_, 0) | (0, _) => top_left,
                _ if x == w - 1 || y == h - 1 => bottom_right,
                _ if y <= room.1 => art[(y - 1) * room.0 + x - 1],
                _ => stone[x - 1],
            });
        }
    }
    DecodedFrame { width: w as u16, height: h as u16, indices, opaque: vec![true; w * h] }
}

/// The eleven plates at the size last drawn, in the palette they were matched to.
#[derive(Default)]
pub(crate) struct IconPlates {
    key: Option<((i32, i32), Ground)>,
    plates: Vec<DecodedFrame>,
}

impl IconPlates {
    fn at(&mut self, sheet: &Sheet, palette: &Palette, ground: Ground, layout: &BannerLayout) -> &[DecodedFrame] {
        let key = Some((layout.size, ground));
        if self.key != key {
            let size = (layout.size.0 as usize, layout.size.1 as usize);
            let large = (0..TROOPS).filter_map(|t| sheet.frame(BANNERS_FEW.frame + t));
            self.plates = large.map(|f| plate(&f, size, layout.slots <= NUMBERED, palette)).collect();
            self.key = key;
        }
        &self.plates
    }

    /// `false` with no `Misc_bat.pl8`: nothing drawn.
    pub(crate) fn draw(&mut self, canvas: &mut Canvas, p: &Pen, live: &LiveBattle, palette: &Palette, ground: Ground) -> bool {
        let Some(sheet) = p.chrome.and_then(|c| c.misc_bat()) else { return false };
        let tiles = live.banner_tiles();
        let layout = live.banner_layout(tiles.len());
        let plates = self.at(sheet, palette, ground, layout);
        for (slot, &(f, men)) in tiles.iter().enumerate().take(layout.slots) {
            let (r, troop) = (layout.rect(slot), live.runner.fighters[f].troop.index());
            let Some(plate) = plates.get(troop) else { continue };
            canvas.blit_opaque(plate, r.x, r.y);
            // `FUN_004239D5` numbers up to 18 plates [V]; our nearest size holds 20.
            if layout.slots <= NUMBERED {
                let men = men.to_string();
                p.body(canvas, r.x + r.w - 3 - p.body_width(&men), r.y + 2, &men, font::TEXT);
            }
            let (frame, ..) = selection_marker(live.runner.size_class(), men as u16, troop);
            if let Some(m) = sheet.frame(frame) {
                canvas.blit(&m, r.x + (r.w - m.width as i32) / 2, r.y + r.h - m.height as i32 - if layout.slots <= BANNERS_FEW.slots { 2 } else { 1 });
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battlefield::ICONS;

    /// A 45 x 50 plate as `Misc_bat`'s: light edge 1, dark edge 2, stone 10, a weapon 60 at y 14..48
    /// with its top row 0.
    fn large() -> DecodedFrame {
        let at = |x: usize, y: usize| match (x, y) {
            (_, 0) | (0, _) => 1,
            (44, _) | (_, 49) => 2,
            (_, 14) => 0,
            (_, 14..48) => 60,
            _ => 10,
        };
        let indices = (0..45 * 50).map(|i| at(i % 45, i / 45)).collect();
        DecodedFrame { width: 45, height: 50, indices, opaque: vec![true; 45 * 50] }
    }

    /// Ablate `h - 1 - FOOT` (use `h - 2`): the marker covers the weapon.
    /// Ablate `1 + ih - ph` (use 1): the plate's empty top stays and the weapon's foot is cut.
    /// Ablate `FOOT` (7) or `div_ceil` (`/`): at 18 x 20 the weapon's top row is cut.
    #[test]
    fn with_no_number_the_whole_weapon_is_over_the_marker() {
        let mut six = [0u8; 768];
        (0..64).for_each(|i| six[i * 3..i * 3 + 3].fill(i as u8));
        let palette = Palette::from_bytes(&six).unwrap();
        for l in ICONS.iter().filter(|l| l.slots > NUMBERED) {
            let (w, h) = (l.size.0 as usize, l.size.1 as usize);
            let p = plate(&large(), (w, h), false, &palette);
            let column: Vec<u8> = (0..h).map(|y| p.indices[y * w + w / 2]).collect();
            assert_eq!((column[0], column[h - 1]), (1, 2), "the edge stays");
            assert!(column[1] < 60, "{w} x {h}: the top row is cut, {column:?}");
            let weapon = column.iter().filter(|&&c| c > 35).count();
            let whole = 34.0 * (w - 2) as f32 / 43.0;
            assert!((weapon as f32 - whole).abs() <= 1.5, "{w} x {h}: {weapon} rows of {whole}");
            assert!(column[h - FOOT..h - 1].iter().all(|&c| c == 10), "{w} x {h}: {column:?}");
        }
    }
}
