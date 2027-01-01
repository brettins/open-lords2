//! [D] ours, C420: the update box under the title page's menu. The original has no updater.

use l2_view::Canvas;

use super::Notice;
use crate::input::Rect;
use crate::shell::{self, font, Pen};

/// [D] page 1's window is x 160..480, y 10..250 (`FUN_0041EA14`); this hangs under it, as wide.
const X: i32 = 0xA0;
const Y: i32 = 256;
const COLS: i32 = 0x14;
/// [D] C471: height in 16-pixel cells, 5 for one line with no button, else 6, so the words keep at least 12 pixels to [`shell::RIM`].
const ROWS: i32 = 6;
const PAD: i32 = shell::RIM + 12;
const LINE: i32 = 18;
const FACE: shell::Face = shell::Face::Small;
pub const BUTTON: Rect = Rect { x: X + COLS * 16 - PAD - 84, y: Y + (ROWS * 16 - 24) / 2, w: 84, h: 24 };
const BAR: Rect = Rect { x: X + PAD, y: Y + 52, w: 168, h: 12 };
/// The bar's own pixels: progress counts in these, so the page is drawn again only when it moves.
pub const STEPS: u64 = (BAR.w - 4) as u64;
/// Width left for words beside the button.
pub const TEXT_W: i32 = BUTTON.x - (X + PAD) - 12;

pub fn steps(done: u64, total: u64) -> u64 {
    STEPS * done.min(total) / total.max(1)
}

pub fn draw(canvas: &mut Canvas, pen: &Pen, notice: &Notice, hover: bool) {
    // No red capitals: the box marks nothing by colour.
    let pen = &Pen { caps: None, ..*pen };
    let bar = notice.progress();
    let label = notice.button();
    let width = if label.is_some() { TEXT_W } else { COLS * 16 - 2 * PAD };
    let lines = notice.lines(|l| pen.width_in(FACE, l) <= width);
    let rows = lines.len() as i32 + i32::from(bar.is_some());
    let cells = if rows == 1 && label.is_none() { ROWS - 1 } else { ROWS };
    pen.window_from(canvas, shell::WINDOW_SHEET, X, Y, COLS, cells);
    let top = Y + (cells * 16 - rows * LINE) / 2 + 3;
    for (i, l) in lines.iter().enumerate() {
        pen.text_in(FACE, canvas, X + PAD, top + LINE * i as i32, l, font::TEXT);
    }
    if let Some((done, total)) = bar {
        shell::button_recess(canvas, BAR.x, BAR.y, BAR.w, BAR.h);
        let w = steps(done, total);
        canvas.fill_rect(BAR.x + 2, BAR.y + 2, w as i32, BAR.h - 4, font::TEXT);
    }
    if let Some(label) = label {
        let b = BUTTON;
        shell::button_recess(canvas, b.x, b.y, b.w, b.h);
        if hover {
            pen.outline(canvas, b.x + 1, b.y + 1, b.w - 2, b.h - 2, font::TEXT);
        }
        pen.body_centred(canvas, b.x, b.y + 5, b.w, label, font::TEXT);
    }
}
