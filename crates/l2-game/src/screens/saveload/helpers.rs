use super::*;
use l2_view::{text, Canvas};
use crate::press::{Press, Widget};
use crate::input::Rect;
use crate::saves;
use crate::screen::Ctx;
use crate::shell::{Face, Pen};

/// **`g_saveLoadWidgets` as a table, and all four records are kind 4** —
/// `node tools/oracle/kinds.js` files `FUN_004342F3`, `SaveLoad_Cancel` and
/// `SaveLoad_Scroll` under `widget 4`, read out of `+0x0F` of `0x004DDD78` …
/// `0x004DDDC0`. `[V]`
pub(super) fn widgets(shift: (i32, i32)) -> [Widget; 4] {
    const SCROLL: crate::press::Kind = crate::arm!("0x00434346/saveload-scroll", Repeat);
    [
        Widget::new(widget_rect(CONFIRM, shift), crate::arm!("0x004342F3/saveload-confirm", Repeat)),
        Widget::new(widget_rect(CANCEL, shift), crate::arm!("0x00434308/saveload-cancel", Repeat)),
        Widget::new(widget_rect(SCROLL_UP, shift), SCROLL),
        Widget::new(widget_rect(SCROLL_DOWN, shift), SCROLL),
    ]
}

/// `Widget_Draw` `0x0040CFD2`: `g_systemSheet`, which the front end fills from `System2.pl8`. [V]
pub(in crate::screens) fn draw_widget(ctx: &Ctx, canvas: &mut Canvas, front_end: bool, r: Rect, frame: usize) {
    let drawn = if front_end {
        let f = ctx.assets.shell.sheet(FRONT_END_SYSTEM).and_then(|s| s.frame(frame));
        f.map(|f| canvas.blit(&f, r.x, r.y)).is_some()
    } else {
        ctx.assets.chrome.as_ref().is_some_and(|c| c.draw_system(canvas, frame, r.x, r.y))
    };
    if !drawn {
        crate::shell::button_recess(canvas, r.x, r.y, r.w, r.h);
    }
}

/// `Widget_Draw` (`0x0040CFD2`): the thumb up and the thumb down, frame + 1 while held.
pub(crate) fn draw_hands(ctx: &Ctx, canvas: &mut Canvas, front_end: bool, press: &Press, at: [Rect; 2]) {
    for (i, frame) in [system::THUMB_UP, system::THUMB_DOWN].into_iter().enumerate() {
        draw_widget(ctx, canvas, front_end, at[i], frame + usize::from(press.is_pressed(i)));
    }
}

/// [D] C410, C411: a name cut to `width` with three dots, as the bug list's lines are.
pub(super) fn fit(pen: &Pen, face: Face, s: &str, width: i32) -> String {
    crate::screens::options::quirk_line(s, "", width, |t| pen.width_in(face, t))
}

pub(super) const DIR_LINE: (i32, i32) = (BOX_X + 4, BOX_Y + BOX_ROWS * 16 - 12);

pub(super) fn ours(detail: &str) -> String {
    format!("OURS: {detail}")
}

/// [D] ours, C239: no L2.eng string says this; 40/4 stays for every other failure.
pub fn mismatch_lines(found: u32, expected: u32) -> [String; 2] {
    let age = if found < expected { "an older" } else { "a newer" };
    [
        format!("This save was made by {age} build of the game"),
        format!("(save format {found}; this build reads {expected})."),
    ]
}

/// [D] C245: no L2.eng string says this.
pub const NETWORK_LINES: [&str; 2] =
    ["Only the host saves a network game.", "Continue one from Multiple players."];

/// What a failed load leaves on the box; `None` closes it.
pub fn load_failure(e: &saves::Error, front: bool) -> Option<Status> {
    if let Some((found, expected)) = e.version_mismatch() {
        return Some(Status::Mismatch { found, expected });
    }
    front.then(|| Status::Failed(e.to_string()))
}

pub(super) fn directory_line(dir: &str) -> String {
    let room = BOX_X + BOX_COLS * 16 - 4 - DIR_LINE.0;
    let whole = ours(dir);
    if text::width(&whole) <= room {
        return whole;
    }
    let chars: Vec<char> = dir.chars().collect();
    let fixed = ours("...").chars().count() as i32;
    let keep = ((room + 1) / text::ADVANCE - fixed).max(0) as usize;
    let tail: String = chars[chars.len().saturating_sub(keep)..].iter().collect();
    ours(&format!("...{tail}"))
}

/// **`FUN_00403CF4(x, y, w, h, colour)`** — four `FUN_00403A8F` lines, **all in
/// the caller's one colour**,
/// body:
///
/// ```c
/// FUN_00403A8F(x,         y,         x + w - 1, y,         c);   /* top    */
/// FUN_00403A8F(x,         y + h - 1, x + w - 1, y + h - 1, c);   /* bottom */
/// FUN_00403A8F(x,         y,         x,         y + h - 1, c);   /* left   */
/// FUN_00403A8F(x + w - 1, y,         x + w - 1, y + h - 1, c);   /* right  */
/// ```
///
/// It is **not** `Ui_DrawInsetRect` (`0x00403DEB`), which takes four arguments
/// and lights `0x10` / `0x1F` on opposite corners; `shell::inset_rect` is that
/// one and three other screens use it. This module drew the save box's four
/// rectangles through it until the painter's call was read
/// name.
pub fn rect_outline(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, colour: u8) {
    canvas.fill_rect(x, y, w, 1, colour);
    canvas.fill_rect(x, y + h - 1, w, 1, colour);
    canvas.fill_rect(x, y, 1, h, colour);
    canvas.fill_rect(x + w - 1, y, 1, h, colour);
}

