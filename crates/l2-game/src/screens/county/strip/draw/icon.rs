use l2_view::{text, Canvas};
use crate::screen::Ctx;

pub(crate) fn draw_strip_icon(ctx: &Ctx, canvas: &mut Canvas, frame: usize, x: i32, y: i32, label: &str) {
    let drawn = ctx.assets.chrome.as_ref().is_some_and(|ch| ch.draw_misc(canvas, frame, x, y));
    if !drawn {
        text::draw(canvas, x, y + 8, label, ctx.assets.ink.dim);
    }
}

