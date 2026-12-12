//! [D] #303: a bug's explanation, in a box beside its row while the row is highlighted. Ours;
//! the box is `ToolTip_Draw` 0x00476E95's, its fill and its one-pixel edge [V] (`docs/oracle-checks/check-303-bugs-tip.json`).
use crate::input::Rect;
use crate::shell::{font, Face, Pen};
use crate::tooltip::{FILL, INK};
use l2_view::Canvas;

/// [D] #303: in the pixels the box is drawn in: its lines' width, the clear edge round them,
/// `Fntl2_9.pl8`'s 14 rows at a pitch of 16, and the space between a row's last word and the box.
pub const TIP_W: i32 = 440;
const TIP_PAD: i32 = 8;
const TIP_LINE: i32 = 16;
const TIP_GAP: i32 = 14;

/// [D] #303: right of `text_end`, the longest row's last word, when it fits `within`, so it covers
/// no row; else over or under the row, on the side the highlight came from (`over`) when it fits.
pub fn quirk_tip_at(row: Rect, text_end: i32, lines: usize, within: Rect, over: bool) -> Rect {
    let (w, h) = (TIP_W + 2 * TIP_PAD, lines as i32 * TIP_LINE + 2 * TIP_PAD);
    let bottom = within.y + within.h;
    if text_end + TIP_GAP + w <= within.x + within.w {
        return Rect::new(text_end + TIP_GAP, (row.y - TIP_PAD).min(bottom - h).max(within.y), w, h);
    }
    let (above, under) = (row.y - h, row.y + row.h);
    let y = if (over && above >= within.y) || under + h > bottom { above } else { under };
    Rect::new(within.x + within.w - w, y, w, h)
}

pub fn draw_quirk_tip(canvas: &mut Canvas, plain: &Pen, at: Rect, lines: &[String]) {
    canvas.fill_rect(at.x, at.y, at.w, at.h, FILL);
    plain.outline(canvas, at.x, at.y, at.w, at.h, INK);
    for (n, line) in lines.iter().enumerate() {
        plain.text_in(Face::Small, canvas, at.x + TIP_PAD, at.y + TIP_PAD + n as i32 * TIP_LINE, line, font::TEXT);
    }
}
