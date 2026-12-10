use l2_view::Canvas;

use super::{Mode, Row, StyleScreen, ROWS};
use crate::game::{Part, Style};
use crate::input::Rect;
use crate::screen::Ctx;
use crate::screens::options::{quirk_fixes_word, Words, WIDGET_FRAME};
use crate::screens::setup;
use crate::shell::{self, font, Pen};

/// Setup pages 5 and 6: `FUN_00403EE4(0x6E, 0x74, 0xA4, 0x18)` and the same at `x = 0x16E`.
pub const PAIR_X: [i32; 2] = setup::PAIR_X;
pub const PAIR_W: i32 = setup::PAIR_W;
pub const BUTTON_H: i32 = setup::ITEM_H;
pub const WIDGET: i32 = 24;

/// `Panels2.pl8`, the front end's box sheet; pages 5 and 6 open theirs at (0x40, 0x32), 0x20 wide.
const BOX_SHEET: &str = "Panels2.pl8";
pub const FIRST_BOX: (i32, i32, i32, i32) = (0x40, 0x32, 0x20, 0x14);
const FIRST_HEAD_Y: i32 = 0x50;
pub const FIRST_PAIR_Y: i32 = setup::PAIR_Y;
const FIRST_TEXT_Y: i32 = FIRST_PAIR_Y + BUTTON_H + 0x0C;
const LINE: i32 = 0x10;
pub const KEEP: Rect = Rect { x: 0x140 - PAIR_W / 2, y: 0x110, w: PAIR_W, h: BUTTON_H };
const FIRST_FOOT_Y: i32 = 0x140;

/// Set 1, as the Options panels' `FUN_004093E0`.
pub const PANEL_BOX: (i32, i32, i32, i32) = (0x40, 0x20, 0x20, 0x18);
const PANEL_HEAD: (i32, i32) = (0x50, 0x34);
pub const PANEL_PAIR_Y: i32 = 0x58;
const PANEL_NOTE_Y: i32 = 0x7C;
const ROW_Y: i32 = 0xA8;
const ROW_STEP: i32 = 0x20;
const LABEL_X: i32 = 0x60;
const WIDGET_X: i32 = 0x168;
const STATE_X: i32 = 0x188;
const OK_AT: (i32, i32) = (0x218, 0x170);
const TEXT_W: i32 = 0x1C0;

/// [D] the title page's item size, `FUN_00403EE4(x, y, 192, 24)`, on a box of its own under the
/// title box, which ends at y 250: on the bare backdrop it could not be read.
pub const TITLE_PLATE: Rect = Rect { x: setup::ITEM_X, y: 0x10C, w: setup::ITEM_W, h: BUTTON_H };
pub const TITLE_PLATE_BOX: (i32, i32, i32, i32) = (0xD0, 0x100, 0x0E, 3);
pub const PLATE_TEXT: &str = "Classic or Enhanced";

pub const CLASSIC_TEXT: [&str; 4] =
    ["As it shipped in 1996:", "the 4:3 picture,", "the original battle mouse,", "every bug as it was."];
pub const FOOT: &str = "Change it later: Options, Classic or Enhanced.";

pub fn row_widget(i: usize) -> (i32, i32) {
    (WIDGET_X, ROW_Y + i as i32 * ROW_STEP - 4)
}

/// [D] over the front end a row is the custom-game page's idiom, its value in a recess.
const FRONT_W: i32 = 0x80;
const FRONT_OK_W: i32 = 0x40;

pub fn row_rect(i: usize, front: bool) -> Rect {
    let (x, y) = row_widget(i);
    Rect::new(x, y, if front { FRONT_W } else { WIDGET }, WIDGET)
}

pub fn ok_rect(front: bool) -> Rect {
    let w = if front { FRONT_OK_W } else { WIDGET };
    Rect::new(OK_AT.0 + WIDGET - w, OK_AT.1, w, WIDGET)
}

pub fn enhanced_text() -> Vec<&'static str> {
    let mut v: Vec<&str> = Part::ALL.iter().map(|p| p.label()).collect();
    v.push("(single player)");
    v
}

pub fn row_label(row: Row) -> &'static str {
    match row {
        Row::Part(Part::Wide) => "Wide screen",
        Row::Part(Part::SharpText) => "Sharp text",
        Row::Part(Part::BattleZoom) => "Battles open zoomed out",
        Row::Part(Part::ModernControls) => "Battle controls",
        Row::Part(Part::BattleFixes) => "Fix battle bugs, new solo games",
        Row::OriginalBugs => "All the original's bugs",
    }
}

/// The line under the panel's pair: what the rows are now, or what a pending pick would change.
pub fn note(ctx: &Ctx, pending: Option<Style>) -> String {
    let p = &ctx.game.prefs;
    match (pending, Style::of(p)) {
        (Some(s), _) => {
            let parts: Vec<&str> = s.changes(p).iter().map(|c| row_label(Row::Part(*c))).collect();
            format!("{} changes: {}. Click {} again to apply.", s.name(), parts.join(", "), s.name())
        }
        (None, Some(s)) => format!("Now: {}.", s.name()),
        (None, None) => "Now: Custom, your own mix of the rows below.".into(),
    }
}

fn state_word(row: Row, ctx: &Ctx) -> String {
    let a = &ctx.assets.shell;
    match row {
        Row::Part(Part::ModernControls) => Words::Controls.word(a, Part::ModernControls.get(&ctx.game.prefs)),
        Row::Part(part) => Words::YesNo.word(a, part.get(&ctx.game.prefs)),
        Row::OriginalBugs => format!("{} fixed", quirk_fixes_word(ctx.game, true)),
    }
}

pub(super) fn paint(s: &StyleScreen, ctx: &Ctx, canvas: &mut Canvas) {
    let a = &ctx.assets.shell;
    let head = Pen {
        assets: a,
        ink: &ctx.assets.ink,
        chrome: ctx.assets.chrome.as_ref(),
        shadow: Some(font::SHADOW_GATEWAY),
        caps: Some(1),
    };
    if s.mode().is_panel() {
        return paint_panel(s, ctx, canvas, &head);
    }
    if !shell::background(canvas, a, setup::SetupPage::Title.background()) {
        canvas.clear(ctx.assets.ink.background);
    }
    let pen = head.flat();
    let (x, y, cols, rows) = FIRST_BOX;
    pen.window_from(canvas, BOX_SHEET, x, y, cols, rows);
    head.heading_centred(canvas, x, FIRST_HEAD_Y, cols * 16, "How would you like to play?", font::TEXT);
    let lit = |i: usize| if i == s.selected() { font::HIGHLIGHT } else { font::TEXT };
    let labels = ["Classic", "Enhanced", "Keep my settings"];
    for (i, r) in s.buttons().iter().enumerate() {
        shell::button_recess(canvas, r.x, r.y, r.w, r.h);
        pen.body_centred(canvas, r.x + 2, r.y + 6, r.w - 4, labels[i], lit(i));
    }
    let columns = [CLASSIC_TEXT.to_vec(), enhanced_text()];
    for (i, lines) in columns.iter().enumerate() {
        for (n, line) in lines.iter().enumerate() {
            pen.body(canvas, PAIR_X[i] + 4, FIRST_TEXT_Y + n as i32 * LINE, line, font::TEXT);
        }
    }
    pen.body_centred(canvas, x, FIRST_FOOT_Y, cols * 16, FOOT, font::TEXT);
}

fn paint_panel(s: &StyleScreen, ctx: &Ctx, canvas: &mut Canvas, head: &Pen) {
    let front = s.mode() == Mode::FrontPanel;
    // [D] #133: setup's `draw_page` pens over the front end; Screen_AdvancedOptions 0x00414F68's in a game.
    let pen = if front { head.flat() } else { Pen { shadow: Some(font::SHADOW), caps: None, ..*head } };
    let title = if front { *head } else { pen };
    let (x, y, cols, rows) = PANEL_BOX;
    match s.mode() {
        Mode::FrontPanel => pen.window_from(canvas, BOX_SHEET, x, y, cols, rows),
        _ => pen.window(canvas, x, y, cols, rows, 1),
    }
    title.heading(canvas, PANEL_HEAD.0, PANEL_HEAD.1, "Classic or Enhanced", font::TEXT);
    // [D] UX review: red is what the rows are; a pending pick is the note's.
    let now = Style::of(&ctx.game.prefs);
    for (i, r) in s.buttons().iter().enumerate() {
        let style = [Style::Classic, Style::Enhanced][i];
        let ink = if now == Some(style) { font::HIGHLIGHT } else { font::TEXT };
        shell::button_recess(canvas, r.x, r.y, r.w, r.h);
        pen.body_centred(canvas, r.x + 2, r.y + 6, r.w - 4, style.name(), ink);
    }
    pen.body_wrapped(canvas, PANEL_HEAD.0, PANEL_NOTE_Y, TEXT_W, &note(ctx, s.pending()), font::TEXT);
    for (i, row) in ROWS.iter().enumerate() {
        let ly = ROW_Y + i as i32 * ROW_STEP;
        pen.body(canvas, LABEL_X, ly, row_label(*row), font::TEXT);
        let word = state_word(*row, ctx);
        let r = row_rect(i, front);
        if front {
            let ink = if s.is_pressed(i) { font::HIGHLIGHT } else { font::TEXT };
            shell::button_recess(canvas, r.x, r.y, r.w, r.h);
            pen.body_centred(canvas, r.x, r.y + 5, r.w, &word, ink);
            continue;
        }
        pen.body(canvas, STATE_X, ly, &word, font::TEXT);
        if !pen.system_frame(canvas, WIDGET_FRAME + usize::from(s.is_pressed(i)), r.x, r.y) {
            shell::button_recess(canvas, r.x, r.y, r.w, r.h);
        }
    }
    let ok = ok_rect(front);
    if front {
        shell::button_recess(canvas, ok.x, ok.y, ok.w, ok.h);
        pen.body_centred(canvas, ok.x, ok.y + 5, ok.w, "OK", font::TEXT);
    } else {
        pen.ok_button(canvas, ok.x, ok.y, 0);
    }
}
