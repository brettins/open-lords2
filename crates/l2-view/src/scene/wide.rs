//! #55, C286 `[D]` ours: the battlefield on a frame wider than 640. The original
//! 15 x 14 window at the camera keeps its meaning and sits in the field's middle;
//! the extra columns go either side of it, the panel staying at x 480.

use super::*;

/// The field's columns on a frame `640 + extra` wide, in the battlefield's own x.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Wide {
    /// The field's left edge: 0 at 640, `-extra` wider.
    pub left: i32,
    /// Where the camera's column starts: whole tiles right of `left`, so the
    /// first column is whole, and within half a tile of centring the window.
    pub shift: i32,
}

/// `FIELD_CLIP`'s right edge, the panel's left: `0x1E0`.
pub const FIELD_RIGHT: i32 = ORIGIN_X + VIEW_COLS as i32 * TILE;

impl Wide {
    pub const NONE: Wide = Wide { left: 0, shift: 0 };

    pub fn of(frame_w: i32) -> Wide {
        let extra = (frame_w - crate::canvas::WIDTH as i32).max(0);
        let side = (extra / 2 + TILE / 2) / TILE * TILE;
        Wide { left: -extra, shift: side - extra }
    }

    /// The first column drawn, from the camera's; whole at `left`.
    pub fn first(self) -> i32 {
        (self.left - self.shift) / TILE
    }

    /// The last column drawn, from the camera's; the panel may cut it.
    pub fn last(self) -> i32 {
        (FIELD_RIGHT - 1 - self.shift).div_euclid(TILE)
    }

    /// The last column drawn whole.
    pub fn last_whole(self) -> i32 {
        (FIELD_RIGHT - self.shift).div_euclid(TILE) - 1
    }

    /// Screen x of column `col` from the camera's.
    pub fn x(self, col: i32) -> i32 {
        ORIGIN_X + self.shift + col * TILE
    }

    /// `FIELD_CLIP` from the field's left edge.
    pub fn clip(self) -> Clip {
        Clip::new(ORIGIN_X + self.left, FIELD_CLIP.y0, FIELD_CLIP.x1, FIELD_CLIP.y1)
    }

    /// `FUN_0047ED34`'s clamp for this width: every column drawn whole is on the
    /// field, so cell 0 and cell 79 can each be seen whole.
    pub fn camera(self, x: i32, y: i32) -> Camera {
        let x = x.clamp(-self.first(), DIM as i32 - 1 - self.last_whole());
        Camera { x: x as usize, y: y.clamp(0, (DIM - VIEW_ROWS) as i32) as usize, wide: self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C286. Ablation, run: `side` without the rounding cuts the first column at 853.
    #[test]
    fn a_wide_field_keeps_the_original_window_in_its_middle() {
        assert_eq!(Wide::of(640), Wide::NONE);
        assert_eq!((Wide::NONE.first(), Wide::NONE.last(), Wide::NONE.last_whole()), (0, 14, 14));
        assert_eq!(Wide::NONE.clip(), FIELD_CLIP);
        assert_eq!(Wide::NONE.camera(-5, 99), Camera { x: 0, y: (DIM - VIEW_ROWS) as usize, wide: Wide::NONE });
        assert_eq!(Wide::NONE.camera(99, 0).x, DIM - VIEW_COLS);
        for fw in [853, 960, 1706, 2560] {
            let w = Wide::of(fw);
            assert_eq!(w.x(w.first()), w.left, "{fw}: the first column starts at the edge");
            let (window_l, window_r) = (w.x(0), w.x(VIEW_COLS as i32));
            let mid = (w.left + FIELD_RIGHT) / 2;
            assert!(((window_l + window_r) / 2 - mid).abs() <= TILE / 2, "{fw}: centred");
            assert!(w.x(w.last_whole() + 1) <= FIELD_RIGHT && w.x(w.last() + 1) >= FIELD_RIGHT, "{fw}");
            let lo = w.camera(-99, 0).x as i32;
            let hi = w.camera(999, 0).x as i32;
            assert_eq!(lo + w.first(), 0, "{fw}: cell 0 is the first column");
            assert_eq!(hi + w.last_whole(), DIM as i32 - 1, "{fw}: cell 79 is the last whole one");
        }
        assert_eq!(Wide::of(2560).last_whole() - Wide::of(2560).first() + 1, 75);
        assert_eq!(Wide::of(960).last_whole() - Wide::of(960).first() + 1, 25);
    }
}
