//! C410 `[D]`: the box's places. One layout for both places, 38 by 25 cells in the 640 x 480 frame.

use super::super::Mode;
use crate::input::Rect;

pub const BOX: (i32, i32, i32, i32) = (16, 40, 38, 25);
pub const HEAD: (i32, i32) = (32, 56);
const LEFT: i32 = 32;
const TOP: i32 = 90;
const BOTTOM: i32 = 394;
pub const LIST_W: i32 = 268;
pub const ROW: i32 = 30;
pub const EDGE: i32 = 2;
pub const PAD: i32 = 4;
pub const NAME_BOX: Rect = Rect::new(LEFT, TOP, LIST_W, 24);
/// `Edit_Begin`'s pixel limit (`0x00402009`), one letter short of the name box.
pub const NAME_PIXELS: i32 = NAME_ROOM - 18;
/// `Edit_TypeChar` (`0x00401A20`) measures before it adds, so the last letter goes past the limit.
pub const NAME_ROOM: i32 = LIST_W - 2 * (EDGE + PAD);
pub const ARROW: i32 = l2_view::chrome::system::ARROW;
const RAIL_X: i32 = LEFT + LIST_W + 6;
pub const SIDE_X: i32 = 344;
pub const SIDE_R: i32 = 608;
pub const MAP: (i32, i32) = (SIDE_X, TOP);
pub const KEY: (i32, i32) = (MAP.0 + l2_view::chrome::MINIMAP_DIM + 8, TOP + 2);
pub const KEY_STEP: i32 = 16;
pub const SIDE_NAME_Y: i32 = TOP + l2_view::chrome::MINIMAP_DIM + 12;
pub const NAME_STEP: i32 = 18;
/// 64 characters, [`crate::saves::MAX_NAME`], in the body face.
pub const NAME_LINES: usize = 4;
pub const FACTS_GAP: i32 = 4;
pub const FACT_STEP: i32 = 12;
const HAND: i32 = super::super::CONFIRM.3;
pub const YES: Rect = Rect::new(SIDE_R - 2 * HAND - 8, BOTTOM - HAND, HAND, HAND);
pub const NO: Rect = Rect::new(SIDE_R - HAND, BOTTOM - HAND, HAND, HAND);
pub const STATUS: (i32, i32) = (LEFT + EDGE + PAD, BOTTOM + 12);

/// The question's own box, over the list, so the save's map and facts stay in view beside it.
pub const ASK_BOX: (i32, i32, i32, i32) = (24, 152, 19, 9);
/// No row is drawn that the question would cut in two.
pub const fn under_ask(r: Rect) -> bool {
    r.y + r.h > ASK_BOX.1 && r.y < ASK_BOX.1 + ASK_BOX.3 * 16
}

const ASK_MID: i32 = ASK_BOX.0 + ASK_BOX.2 * 8;
pub const ASK_ROW: (i32, i32) = (ASK_BOX.0 + (ASK_BOX.2 * 16 - LIST_W) / 2, ASK_BOX.1 + 50);
pub const ASK_YES: Rect = Rect::new(ASK_MID - HAND - 6, ASK_BOX.1 + 94, HAND, HAND);
pub const ASK_NO: Rect = Rect::new(ASK_MID + 6, ASK_BOX.1 + 94, HAND, HAND);

pub const fn page_rows(mode: Mode) -> usize {
    match mode {
        Mode::Load => 10,
        Mode::Save => 9,
    }
}

pub const fn list_box(mode: Mode) -> Rect {
    let h = page_rows(mode) as i32 * ROW + 2 * EDGE;
    Rect::new(LEFT, BOTTOM - h, LIST_W, h)
}

pub const fn row_box(mode: Mode, i: usize) -> Rect {
    let l = list_box(mode);
    Rect::new(l.x + EDGE, l.y + EDGE + i as i32 * ROW, l.w - 2 * EDGE, ROW)
}

/// The bin's press area, at the right of a row's first line.
pub const fn bin_box(row: Rect) -> Rect {
    Rect::new(row.x + row.w - 20, row.y, 20, 18)
}

pub const fn up_box(mode: Mode) -> Rect {
    Rect::new(RAIL_X, list_box(mode).y, ARROW, ARROW)
}

pub const fn down_box() -> Rect {
    Rect::new(RAIL_X, BOTTOM - ARROW, ARROW, ARROW)
}

pub const fn rail_box(mode: Mode) -> Rect {
    let up = up_box(mode);
    Rect::new(RAIL_X + 7, up.y + ARROW + 4, 10, down_box().y - up.y - ARROW - 8)
}

/// The part of the rail that stands for the rows in view.
pub fn grip_box(mode: Mode, top: usize, rows: usize) -> Rect {
    let (rail, page) = (rail_box(mode), page_rows(mode));
    let rows = rows.max(page) as i32;
    let h = (rail.h * page as i32 / rows).max(12);
    let room = (rows - page as i32).max(1);
    Rect::new(rail.x, rail.y + (rail.h - h) * top as i32 / room, rail.w, h)
}
