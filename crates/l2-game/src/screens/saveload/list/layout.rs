//! C410 `[D]`: the box's places in the 640 x 480 frame.

use super::super::Mode;
use l2_view::Canvas;

use crate::input::Rect;
use crate::shell::{font, Pen};

pub const BOX: (i32, i32, i32, i32) = (16, 40, 38, 25);
/// [I] `Panels2.pl8`'s border is 12 pixels of bevel, measured from a picture of it.
pub const STONE: (i32, i32, i32, i32) = (8, 24, 39, 27);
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
pub const FIELD_KEY_X: i32 = MAP.0 + l2_view::scene::OVERVIEW_SIDE as i32 + 8;
pub const KEY_HEAD: i32 = 14;
pub const fn name_y(picture: i32) -> i32 {
    TOP + picture + 12
}
pub const NAME_STEP: i32 = 18;
/// 64 characters, [`crate::saves::MAX_NAME`], in the body face.
pub const NAME_LINES: usize = 4;
pub const FACTS_GAP: i32 = 4;
pub const FACT_STEP: i32 = 12;
const HAND: i32 = super::super::CONFIRM.3;
pub const YES: Rect = Rect::new(SIDE_R - 2 * HAND - 8, BOTTOM - HAND, HAND, HAND);
pub const NO: Rect = Rect::new(SIDE_R - HAND, BOTTOM - HAND, HAND, HAND);
pub const STATUS: (i32, i32) = (LEFT + EDGE + PAD, BOTTOM + 12);

/// [D] C471: the question and the hands stand as far from the stone's rim (`shell::RIM`) as the list does at its sides.
pub const ASK_BOX: (i32, i32, i32, i32) = (160, 152, 20, 11);
pub const ASK_LIST: Rect = Rect::new(ASK_BOX.0 + (ASK_BOX.2 * 16 - LIST_W) / 2, ASK_BOX.1 + 62, LIST_W, ROW + 2 * EDGE);
pub const ASK_ROW: Rect = Rect::new(ASK_LIST.x + EDGE, ASK_LIST.y + EDGE, LIST_W - 2 * EDGE, ROW);
/// [D] C410: right of the whole list, so a quick extra press on a row or its bin answers nothing.
pub const ASK_YES: Rect = Rect::new(ASK_LIST.x + LIST_W - 2 * HAND - 8, ASK_BOX.1 + 112, HAND, HAND);
pub const ASK_NO: Rect = Rect::new(ASK_LIST.x + LIST_W - HAND, ASK_BOX.1 + 112, HAND, HAND);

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
    rail_between(up_box(mode), down_box())
}

pub const fn rail_between(up: Rect, down: Rect) -> Rect {
    Rect::new(up.x + 7, up.y + ARROW + 4, 10, down.y - up.y - ARROW - 8)
}

/// The part of the rail that stands for the rows in view.
pub fn grip_box(mode: Mode, top: usize, rows: usize) -> Rect {
    grip_on(rail_box(mode), page_rows(mode), top, rows)
}

/// C410: a press on the bar above or below its grip is a page.
pub fn rail_step(grip: Rect, y: i32, page: usize) -> i32 {
    if y < grip.y {
        -(page as i32)
    } else if y >= grip.y + grip.h {
        page as i32
    } else {
        0
    }
}

pub fn draw_rail(canvas: &mut Canvas, pen: &Pen, rail: Rect, grip: Rect) {
    pen.outline(canvas, rail.x, rail.y, rail.w, rail.h, font::TEXT);
    canvas.fill_rect(grip.x, grip.y, grip.w, grip.h, font::TEXT);
}

pub fn scrolled(top: usize, by: i32, rows: usize, page: usize) -> usize {
    (top as i32 + by).clamp(0, rows.saturating_sub(page) as i32) as usize
}

pub fn grip_on(rail: Rect, page: usize, top: usize, rows: usize) -> Rect {
    let rows = rows.max(page) as i32;
    let h = (rail.h * page as i32 / rows).max(12);
    let room = (rows - page as i32).max(1);
    Rect::new(rail.x, rail.y + (rail.h - h) * top as i32 / room, rail.w, h)
}
