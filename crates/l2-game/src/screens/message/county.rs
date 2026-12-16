//! `Msg_DrawWindow` (`0x0047309E`): the county arms, categories `0x03`, `0x10` and `0x12`.

use l2_view::Canvas;

use super::render::{county_name, label};
use crate::message::{self, category, Record};
use crate::screen::Ctx;
use crate::shell::{self, font, Pen};

fn words(ctx: &Ctx, record: &Record, index: usize) -> String {
    crate::arrival::words(&ctx.assets.shell, record.group, index)
}

/// Categories `0x03` and `0x10`, `00470000.c:1764-1779` and `:1596-1611` `[V]`:
///
/// ```c
/// /* 3 */    Ui_DrawCentred(100, county, x, y + 0x20, w, heading);
///            Eng_DrawString(group, 0, x + 0x20, y + 0x40, heading);
/// /* 0x10 */ Ui_DrawCentred(100, county, x + 0x10, y + 0x20, w - 0x20, heading);
///            Ui_DrawCentred(group, 0, x + 0x10, y + 0x40, w - 0x20, heading);
/// /* both */ FUN_0040328E(group, 1, x + 0x20, y + 0x60, w - 0x40, …, body);
/// ```
pub(super) fn draw_county_notice(pen: &Pen, ctx: &Ctx, canvas: &mut Canvas, record: &Record, f: message::Frame) {
    let name = county_name(ctx, record.county);
    let title = label(ctx, record.group);
    if record.category == category::COUNTY_TALL {
        pen.heading_centred(canvas, f.x + 0x10, f.y + 0x20, f.w - 0x20, &name, font::TEXT);
        pen.heading_centred(canvas, f.x + 0x10, f.y + 0x40, f.w - 0x20, &title, font::TEXT);
    } else {
        pen.heading_centred(canvas, f.x, f.y + 0x20, f.w, &name, font::TEXT);
        pen.heading(canvas, f.x + 0x20, f.y + 0x40, &title, font::TEXT);
    }
    pen.body_wrapped(canvas, f.x + 0x20, f.y + 0x60, f.w - 0x40, &words(ctx, record, 1), font::TEXT);
}

/// Which of the castle arm's four endings a record takes: the string beside the number
/// (0 for none), the number, and the closing paragraph. `00470000.c:1665-1692` `[V]`;
/// the table at `0x004D8A3C + castleType * 4` is `free_archers[castleType - 1]`.
pub fn castle_lines(ctx: &Ctx, record: &Record) -> (usize, i32, usize) {
    if record.variant == 1 {
        return (0, 0, 7);
    }
    let t = &ctx.game.kingdom.tables.castle.free_archers;
    let free = |ty: u8| ty.checked_sub(1).and_then(|i| t.get(usize::from(i))).copied().unwrap_or(0);
    let Some(c) = ctx.game.kingdom.counties.get(usize::from(record.county)) else { return (5, 0, 4) };
    if c.castle_building == 0 {
        (5, free(c.castle_type), 2)
    } else if c.castle_building < c.castle_type {
        (6, free(c.castle_type) - free(c.castle_building), 3)
    } else {
        (5, 0, 4)
    }
}

/// Category `0x12`, `00470000.c:1648-1694` `[V]`:
///
/// ```c
/// Ui_DrawCentred(group, 0, x + 0x10, y + 0x18, w - 0x20, heading);
/// Ui_DrawCentred(100, county, x + 0x10, y + 0x34, w - 0x20, body);
/// FUN_0040328E(group, 1, x + 0x20, y + 0x50, w - 0x40, …);
/// if (variant == 1) FUN_0040328E(group, 7, x + 0x20, y + 0x80, w - 0x40, …);
/// else { Ui_DrawNumber(n, '@', " ", x + 0x20, y + 0x80);
///        Eng_DrawString(group, 5 or 6, x + g_penAdvance + 0x20, y + 0x80);
///        FUN_0040328E(group, 2..4, x + 0x20, y + 0xa0, w - 0x40, …); }
/// ```
pub(super) fn draw_castle(pen: &Pen, ctx: &Ctx, canvas: &mut Canvas, record: &Record, f: message::Frame) {
    pen.heading_centred(canvas, f.x + 0x10, f.y + 0x18, f.w - 0x20, &label(ctx, record.group), font::TEXT);
    pen.body_centred(canvas, f.x + 0x10, f.y + 0x34, f.w - 0x20, &county_name(ctx, record.county), font::TEXT);
    pen.body_wrapped(canvas, f.x + 0x20, f.y + 0x50, f.w - 0x40, &words(ctx, record, 1), font::TEXT);
    let (noun, count, close) = castle_lines(ctx, record);
    if noun == 0 {
        pen.body_wrapped(canvas, f.x + 0x20, f.y + 0x80, f.w - 0x40, &words(ctx, record, close), font::TEXT);
        return;
    }
    let x = pen.number_in(shell::Face::Body, canvas, f.x + 0x20, f.y + 0x80, count, '@', " ", font::TEXT);
    pen.body(canvas, x, f.y + 0x80, &words(ctx, record, noun), font::TEXT);
    pen.body_wrapped(canvas, f.x + 0x20, f.y + 0xA0, f.w - 0x40, &words(ctx, record, close), font::TEXT);
}
