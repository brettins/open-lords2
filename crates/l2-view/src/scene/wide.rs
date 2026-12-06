//! #55, C286 `[D]` ours: the battlefield on a frame wider than 640. The original
//! 15 x 14 window at the camera keeps its meaning and sits in the field's middle;
//! the extra columns go either side of it, the panel staying at x 480.
//!
//! #114, C291 `[D]` ours: zoomed out, the same field in a plane at [`crate::fine::FINE`]
//! x the frame's pixels: 32-pixel cells there are `FUN_004BC142`'s 16 on the frame.

use super::*;

/// The field's columns and rows on a frame `640 + extra` wide, in the battlefield's own x.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wide {
    /// The field's left edge: 0 at 640, `-extra` wider.
    pub left: i32,
    /// Where the camera's column starts: whole tiles right of `left`, so the
    /// first column is whole, and within half a tile of centring the window.
    pub shift: i32,
    /// The field's right edge, the panel's left: [`FIELD_RIGHT`].
    pub right: i32,
    /// The field's top: [`ORIGIN_Y`].
    pub top: i32,
    /// Rows drawn: [`VIEW_ROWS`].
    pub rows: i32,
    /// Where the camera's row starts below `top`: 0, or the window centred.
    pub drop: i32,
    /// Frame pixels to this space's: 1, or [`crate::fine::FINE`] zoomed out.
    pub scale: i32,
}

/// `FIELD_CLIP`'s right edge, the panel's left: `0x1E0`.
pub const FIELD_RIGHT: i32 = ORIGIN_X + VIEW_COLS as i32 * TILE;

impl Default for Wide {
    fn default() -> Wide {
        Wide::NONE
    }
}

impl Wide {
    pub const NONE: Wide =
        Wide { left: 0, shift: 0, right: FIELD_RIGHT, top: ORIGIN_Y, rows: VIEW_ROWS as i32, drop: 0, scale: 1 };

    pub fn of(frame_w: i32) -> Wide {
        Wide::span(Self::extra(frame_w), 1)
    }

    /// C291: zoomed out, in the plane `scale` x the frame's pixels.
    pub fn far(frame_w: i32) -> Wide {
        Wide::span(Self::extra(frame_w), crate::fine::FINE as i32)
    }

    pub fn at(frame_w: i32, far: bool) -> Wide {
        if far { Wide::far(frame_w) } else { Wide::of(frame_w) }
    }

    fn extra(frame_w: i32) -> i32 {
        (frame_w - crate::canvas::WIDTH as i32).max(0)
    }

    fn span(extra: i32, scale: i32) -> Wide {
        let (left, right) = (-extra * scale, FIELD_RIGHT * scale);
        let spare = right - left - VIEW_COLS as i32 * TILE;
        let side = (spare / 2 + TILE / 2) / TILE * TILE;
        let rows = VIEW_ROWS as i32 * scale;
        let drop = (rows - VIEW_ROWS as i32) / 2 * TILE;
        Wide { left, shift: left + side - ORIGIN_X, right, top: ORIGIN_Y * scale, rows, drop, scale }
    }

    pub fn is_far(self) -> bool {
        self.scale > 1
    }

    /// The field's left edge on the frame.
    pub fn frame_left(self) -> i32 {
        self.left / self.scale
    }

    /// The first column drawn, from the camera's; whole at `left`.
    pub fn first(self) -> i32 {
        (self.left - self.shift) / TILE
    }

    /// The last column drawn, from the camera's; the panel may cut it.
    pub fn last(self) -> i32 {
        (self.right - 1 - self.shift).div_euclid(TILE)
    }

    /// The last column drawn whole.
    pub fn last_whole(self) -> i32 {
        (self.right - self.shift).div_euclid(TILE) - 1
    }

    /// The first row drawn, from the camera's.
    pub fn first_row(self) -> i32 {
        -self.drop / TILE
    }

    pub fn last_row(self) -> i32 {
        self.first_row() + self.rows - 1
    }

    /// Screen x of column `col` from the camera's.
    pub fn x(self, col: i32) -> i32 {
        ORIGIN_X + self.shift + col * TILE
    }

    /// Screen y of row `row` from the camera's.
    pub fn y(self, row: i32) -> i32 {
        self.top + self.drop + row * TILE
    }

    /// `FIELD_CLIP` from the field's left edge.
    pub fn clip(self) -> Clip {
        Clip::new(ORIGIN_X + self.left, self.top, self.right, self.top + self.rows * TILE)
    }

    /// `FUN_0047ED34`'s clamp for this width: every column drawn whole is on the
    /// field, so cell 0 and cell 79 can each be seen whole. C291: a view wider
    /// than the 80 cells, zoomed out past a 1440 frame, centres them.
    pub fn camera(self, x: i32, y: i32) -> Camera {
        let fit = |v: i32, lo: i32, hi: i32| if hi < lo { (lo + hi) / 2 } else { v.clamp(lo, hi) };
        let x = fit(x, -self.first(), DIM as i32 - 1 - self.last_whole());
        let y = fit(y, -self.first_row(), DIM as i32 - 1 - self.last_row());
        Camera { x: x.max(0) as usize, y: y.max(0) as usize, wide: self }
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
        assert_eq!((Wide::NONE.first_row(), Wide::NONE.last_row()), (0, VIEW_ROWS as i32 - 1));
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

    /// C291. Ablation, run: `drop` 0 puts the camera's window in the top half of the field.
    #[test]
    fn zoomed_out_the_field_shows_twice_the_cells_each_way_round_the_same_window() {
        let past = Wide::far(2560).camera(0, 0);
        assert_eq!(past.x as i32 * 2 + past.wide.first() + past.wide.last_whole(), DIM as i32 - 1, "2560: the 80 cells centred");
        for fw in [640, 853, 960, 1440] {
            let (n, f) = (Wide::of(fw), Wide::far(fw));
            assert_eq!(f.clip(), Clip::new(n.left * 2, ORIGIN_Y * 2, FIELD_RIGHT * 2, (ORIGIN_Y + 448) * 2), "{fw}");
            assert_eq!(f.last_row() - f.first_row() + 1, 2 * VIEW_ROWS as i32, "{fw}: 28 rows");
            assert_eq!(f.x(f.first()), f.left, "{fw}: the first column is whole");
            let cols = |w: Wide| w.last_whole() - w.first() + 1;
            assert!((cols(f) - 2 * cols(n)).abs() <= 1, "{fw}: {} against {}", cols(f), cols(n));
            let (mid_x, mid_y) = ((f.left + f.right) / 2, f.top + f.rows * TILE / 2);
            assert!(((f.x(0) + f.x(VIEW_COLS as i32)) / 2 - mid_x).abs() <= TILE / 2, "{fw}: centred across");
            assert_eq!((f.y(0) + f.y(VIEW_ROWS as i32)) / 2, mid_y, "{fw}: centred down");
            let top = f.camera(0, -99);
            assert_eq!(top.y as i32 + f.first_row(), 0, "{fw}: row 0 is the first row");
            let bottom = f.camera(0, 999);
            assert_eq!(bottom.y as i32 + f.last_row(), DIM as i32 - 1, "{fw}: row 79 is the last");
        }
    }
}
