//! #55, C300 `[D]` ours: the battlefield on a frame wider than 640. The original
//! 15 x 14 window at the camera keeps its meaning and sits in the field's middle;
//! the extra columns go either side of it, the panel staying at x 480.
//!
//! #114, C291 `[D]` ours: zoomed out, the same field in a plane at [`crate::fine::FINE`]
//! x the frame's pixels: 32-pixel cells there are `FUN_004BC142`'s 16 on the frame.

use super::*;

/// The field's columns on a frame `640 + extra` wide, in the battlefield's own x;
/// C291: and its rows, in the fine plane when zoomed out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wide {
    /// The field's left edge: 0 at 640, `-extra` wider.
    pub left: i32,
    /// Where the camera's column starts: whole tiles left of `right`, so the
    /// column by the panel is whole (#177), and within half a tile of centring the window.
    pub shift: i32,
    pub right: i32,
    pub top: i32,
    pub rows: i32,
    /// C291: where the camera's row starts below `top`, the 14 rows centred in 28.
    pub drop: i32,
    /// C291: 1, or [`crate::fine::FINE`] zoomed out.
    pub scale: i32,
    /// #213, C305 `[D]` ours: frame lines the field runs on below its whole rows; 0 at 640.
    pub foot: i32,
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
        Wide { left: 0, shift: 0, right: FIELD_RIGHT, top: ORIGIN_Y, rows: VIEW_ROWS as i32, drop: 0, scale: 1, foot: 0 };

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
        // [D] C305, #177: a part-column falls at the frame's left edge, never beside the panel.
        let margin = if (spare - side) % TILE == 0 { spare - side } else { side };
        let shift = right - VIEW_COLS as i32 * TILE - margin - ORIGIN_X;
        let foot = if extra > 0 { crate::canvas::HEIGHT as i32 - FIELD_CLIP.y1 } else { 0 };
        Wide { left, shift, right, top: ORIGIN_Y * scale, rows, drop, scale, foot }
    }

    /// #270, C305 `[D]` ours: at the west limit the part-column's width goes to the panel, so cell 0 meets the frame's left edge.
    pub fn placed(self, cam_x: i32) -> Wide {
        let (lo, hi) = self.limits_x();
        if hi <= lo || cam_x > lo {
            return self;
        }
        Wide { shift: self.shift - (self.shift - self.left).rem_euclid(TILE), ..self }
    }

    pub fn is_far(self) -> bool {
        self.scale > 1
    }

    pub fn frame_left(self) -> i32 {
        self.left / self.scale
    }

    /// The first column drawn, from the camera's; the frame's left edge may cut it.
    pub fn first(self) -> i32 {
        (self.left - self.shift).div_euclid(TILE)
    }

    /// #177: the first column drawn whole.
    pub fn first_whole(self) -> i32 {
        -((self.shift - self.left).div_euclid(TILE))
    }

    /// The last column drawn, from the camera's; whole at the panel (#177).
    pub fn last(self) -> i32 {
        (self.right - 1 - self.shift).div_euclid(TILE)
    }

    /// The last column drawn whole.
    pub fn last_whole(self) -> i32 {
        (self.right - self.shift).div_euclid(TILE) - 1
    }

    pub fn first_row(self) -> i32 {
        -self.drop / TILE
    }

    pub fn last_row(self) -> i32 {
        self.first_row() + self.rows - 1
    }

    /// #213: the last row drawn, the part-row under the whole ones included.
    pub fn last_drawn_row(self) -> i32 {
        self.last_row() + i32::from(self.foot > 0)
    }

    /// Screen x of column `col` from the camera's.
    pub fn x(self, col: i32) -> i32 {
        ORIGIN_X + self.shift + col * TILE
    }

    pub fn y(self, row: i32) -> i32 {
        self.top + self.drop + row * TILE
    }

    /// `FIELD_CLIP` from the field's left edge; #213: to the frame's last line on a wide frame.
    pub fn clip(self) -> Clip {
        Clip::new(ORIGIN_X + self.left, self.top, self.right, self.top + self.rows * TILE + self.foot * self.scale)
    }

    /// `FUN_0047ED34`'s west and east camera limits: cell 0 and cell 79 each whole.
    fn limits_x(self) -> (i32, i32) {
        (-self.first_whole(), DIM as i32 - 1 - self.last_whole())
    }

    /// `FUN_0047ED34`'s clamp for this width: every column drawn whole is on the
    /// field, so cell 0 and cell 79 can each be seen whole. C291: a view wider
    /// than the 80 cells, zoomed out past a 1440 frame, centres them.
    pub fn camera(self, x: i32, y: i32) -> Camera {
        let fit = |v: i32, lo: i32, hi: i32| if hi < lo { (lo + hi) / 2 } else { v.clamp(lo, hi) };
        let (lo, hi) = self.limits_x();
        let x = fit(x, lo, hi);
        let y = fit(y, -self.first_row(), DIM as i32 - 1 - self.last_row());
        Camera { x: x.max(0) as usize, y: y.max(0) as usize, wide: self.placed(x) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C300, #177. Ablation, run: `shift` measured from `left` again leaves a part-column at the panel at 853.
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
            assert_eq!(w.x(w.last() + 1), FIELD_RIGHT, "{fw}: the column by the panel ends at it (#177)");
            let (window_l, window_r) = (w.x(0), w.x(VIEW_COLS as i32));
            let mid = (w.left + FIELD_RIGHT) / 2;
            assert!(((window_l + window_r) / 2 - mid).abs() <= TILE / 2, "{fw}: centred");
            assert!(w.x(w.last_whole() + 1) <= FIELD_RIGHT && w.x(w.last() + 1) >= FIELD_RIGHT, "{fw}");
            let lo = w.camera(-99, 0).x as i32;
            let hi = w.camera(999, 0).x as i32;
            assert_eq!(lo + w.first_whole(), 0, "{fw}: cell 0 is the first whole column");
            assert_eq!(hi + w.last_whole(), DIM as i32 - 1, "{fw}: cell 79 is the last whole one");
        }
        assert_eq!(Wide::of(2560).last_whole() - Wide::of(2560).first_whole() + 1, 75);
        assert_eq!(Wide::of(960).last_whole() - Wide::of(960).first_whole() + 1, 25);
    }

    /// C291. Ablation, run: `drop` 0 puts the camera's window in the top half of the field.
    #[test]
    fn zoomed_out_the_field_shows_twice_the_cells_each_way_round_the_same_window() {
        let past = Wide::far(2560).camera(0, 0);
        assert_eq!(past.x as i32 * 2 + past.wide.first_whole() + past.wide.last_whole(), DIM as i32 - 1, "2560: the 80 cells centred");
        for fw in [640, 853, 960, 1440] {
            let (n, f) = (Wide::of(fw), Wide::far(fw));
            assert_eq!(f.clip(), Clip::new(n.left * 2, ORIGIN_Y * 2, FIELD_RIGHT * 2, (ORIGIN_Y + 448 + n.foot) * 2), "{fw}");
            assert_eq!(f.last_row() - f.first_row() + 1, 2 * VIEW_ROWS as i32, "{fw}: 28 rows");
            assert_eq!(f.x(f.last() + 1), f.right, "{fw}: the column by the panel is whole");
            let cols = |w: Wide| w.last_whole() - w.first_whole() + 1;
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

    /// #270, C305. Ablation, run: `camera` returning `self` for `wide` leaves 21 px at 853 beside cell 0.
    #[test]
    fn scrolled_fully_west_cell_0_meets_the_frames_left_edge() {
        for fw in [853, 960, 1706] {
            for scale in [1, 2] {
                let w = Wide::span(Wide::extra(fw), scale);
                if w.limits_x().1 <= w.limits_x().0 {
                    continue;
                }
                let west = w.camera(-99, 0);
                assert_eq!(west.wide.x(-(west.x as i32)), ORIGIN_X + w.left, "{fw}x{scale}: cell 0 at the frame's left");
                assert!(west.wide.x(west.wide.last() + 1) >= w.right, "{fw}x{scale}: the field still runs to the panel");
                let next = w.camera(west.x as i32 + 1, 0);
                assert_eq!(next.wide, w, "{fw}x{scale}: one cell east is the panel-aligned layout");
                assert_eq!(w.camera(999, 0).wide, w, "{fw}x{scale}: the east end is unchanged (#177)");
            }
        }
        assert_eq!(Wide::NONE.camera(-5, 0).wide, Wide::NONE);
    }

    /// #213, C305. Ablation, run: `foot` 0 stops the field at line 472 on a wide frame.
    #[test]
    fn a_wide_field_runs_to_the_frames_last_line_and_640_keeps_472() {
        assert_eq!(Wide::of(640).clip(), FIELD_CLIP);
        assert_eq!(Wide::far(640).clip().y1, 472 * 2);
        assert_eq!((Wide::of(640).last_drawn_row(), Wide::of(853).last_drawn_row()), (13, 14));
        for fw in [853, 960, 2560] {
            assert_eq!(Wide::of(fw).clip().y1, 480, "{fw}");
            assert_eq!(Wide::far(fw).clip().y1, 480 * 2, "{fw}: zoomed out, in the fine plane");
            let (n, south) = (Wide::of(fw), Wide::of(fw).camera(0, 999));
            assert_eq!(south.y as i32 + n.last_row(), DIM as i32 - 1, "{fw}: row 79 stays whole at the south limit");
        }
    }
}
