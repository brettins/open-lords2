//! [D] C283, #153, #276: the bugs page's list. The original has no such page; the
//! layout is ours and the faces are its own.
use super::*;
use crate::input::Rect;
use crate::screen::Ctx;
use crate::shell::{self, font, Face, Pen};
use l2_view::Canvas;

/// [D] #276: `Fntl2_9.pl8`'s capital is 11 rows; a descender's last row shares the next line's first.
const QUIRK_ROW_H: i32 = 13;
const QUIRK_BOX_X: i32 = 0x20;
/// [D] C283, #276: the drawn box; the press is the whole row, [`OptionsScreen::quirk_hit`].
const QUIRK_BOX: i32 = 12;
pub const QUIRK_LIST_X: i32 = QUIRK_BOX_X + 17;
/// [D] #276: right of the title, under the count: the tick that fixes or restores every bug.
const QUIRK_PARENT: (i32, i32) = (0x190, 0x40);
/// [D] issue #110: a row's text stops 8 px short of the arrows' and OK's column.
pub const QUIRK_TEXT_RIGHT: i32 = QUIRK_SCROLL[0].0 - 8;
/// [D] #153, #276: the default, said once in a player's words, where a bug's explanation goes.
pub const QUIRK_NOTE: &str = "Unticked bugs play as in the original game. Tick one to fix it. Point at a bug, or press Up or Down, to read more about it.";
/// [D] #300: a network game's rule rows are the host's and do not answer a click.
pub const QUIRK_NOTE_ONLINE: &str = "The host's fixes apply. Only Screen and sound rows can change. Point at a bug, or press Up or Down, to read more about it.";
/// [D] #300: a network game carried on alone.
pub const QUIRK_NOTE_ALONE: &str = "This game keeps its network fixes. A new game uses your own. Point at a bug, or press Up or Down, to read more about it.";
/// [D] issue #110: in a network game a locked row keeps this and gives up the end of its summary.
pub const QUIRK_LOCK: &str = "  (fixed online)";
/// [D] #276: the group headings' ink, which no row is drawn in: index 4 is (0, 0, 0x20) in
/// `Base01.256`, `T32_bat1.256` and `T32_stn1.256` [V], the campaign's, the battle's and the siege's.
const QUIRK_HEADING_INK: u8 = 0x04;

/// [D] issue #110, #276: `summary` with `lock` after it, the summary cut to `...` until it fits in
/// `room`. #303: no code; a row is a sentence, and its code is in [`quirk_strip`].
pub fn quirk_line(summary: &str, lock: &str, room: i32, width: impl Fn(&str) -> i32) -> String {
    let whole = format!("{summary}{lock}");
    if width(&whole) <= room {
        return whole;
    }
    let mut cut: Vec<char> = summary.chars().collect();
    while cut.pop().is_some() {
        let kept: String = cut.iter().collect();
        let line = format!("{}...{lock}", kept.trim_end_matches([' ', ',']));
        if width(&line) <= room {
            return line;
        }
    }
    lock.trim_start().to_string()
}

/// [D] #303: the box's words for one bug, and after them its code, `docs/bugs.md`'s name for it.
pub fn quirk_strip(row: QuirkRow) -> String {
    format!("{} ({})", quirk_detail(row), row.entry)
}

/// [D] #276: a press or Space on a row.
pub(super) fn toggle_quirk(i: usize, game: &mut crate::Game) {
    let row = quirk_rows()[i];
    let now = quirk_reproduced(row, game);
    set_quirk(row, !now, game);
}

/// [D] #276: the list's measures in the frame's pixels. `gap` is the clear rows above a group
/// heading that is not the first line in view; `strip_y` the rule over the explanation, `strip_w`
/// its lines' width: drawn fine, two thirds of the list's, so a line is not twice a row's length.
pub struct QuirkLay {
    pitch: i32,
    gap: i32,
    list_y: i32,
    pub lines: usize,
    pub strip_y: i32,
    strip_w: i32,
    pub strip_lines: usize,
}

/// [D] #276: one glyph pixel to a frame pixel; `Fntl2_9.pl8`'s 14 rows at a pitch of 13.
const PLAIN: QuirkLay = QuirkLay { pitch: QUIRK_ROW_H, gap: 4, list_y: 0x50, lines: QUIRK_ROWS, strip_y: 0x182, strip_w: QUIRK_TEXT_RIGHT - QUIRK_BOX_X, strip_lines: 3 };
/// [D] #276, #371: on C291's fine plane, half size with every glyph pixel: 14 rows at a pitch of 20 of the plane's, 10 of the frame's, so 31 lines fit.
const FINE: QuirkLay = QuirkLay { pitch: 10, gap: 2, list_y: 0x48, lines: QUIRK_ROWS_FINE, strip_y: 0x188, strip_w: (QUIRK_TEXT_RIGHT - QUIRK_BOX_X) * 2 / 3, strip_lines: 3 };
/// [D] #276: `window::scale` from which the list is drawn fine, a glyph pixel a screen pixel or more.
const QUIRK_FINE_FROM: u32 = 2;

pub fn quirk_fine(assets: &crate::game::Assets) -> bool {
    assets.window_scale >= QUIRK_FINE_FROM
}

pub fn quirk_lay(fine: bool) -> &'static QuirkLay {
    if fine { &FINE } else { &PLAIN }
}

/// [D] #276: the drawn pixels to one of the frame's.
fn fine_k(fine: bool) -> i32 {
    if fine { l2_view::fine::FINE as i32 } else { 1 }
}

/// [D] #276: where the words beside a box at `box_x` start; drawn fine (`k` 2) a position is doubled and the box is not.
fn words_x(k: i32, box_x: i32) -> i32 {
    box_x * k + QUIRK_LIST_X - QUIRK_BOX_X
}

/// [D] #276: line `slot`'s top with line `top` first in view.
fn line_y(fine: bool, top: usize, slot: usize) -> i32 {
    let lay = quirk_lay(fine);
    let gaps = quirk_items().iter().skip(top + 1).take(slot).filter(|it| matches!(it, QuirkItem::Heading(_))).count();
    lay.list_y + slot as i32 * lay.pitch + gaps as i32 * lay.gap
}

impl OptionsScreen {
    pub fn quirk_top(&self) -> usize {
        self.top
    }

    /// #276: the highlighted bug, an index into [`quirk_rows`].
    pub fn quirk_highlight(&self) -> Option<usize> {
        self.hover
    }

    /// [D] #276: the window's size picks the layout; a list that grew keeps its end in view.
    pub(super) fn fit_quirks(&mut self, assets: &crate::game::Assets) {
        self.fine = quirk_fine(assets);
        self.top = self.top.min(quirk_items().len().saturating_sub(quirk_lay(self.fine).lines));
        self.hide_hover();
    }

    /// [D] #276: no box for a row out of view.
    fn hide_hover(&mut self) {
        if self.hover.is_some_and(|i| self.quirk_slot(i).is_none()) {
            self.hover = None;
            self.tip = false;
        }
    }

    /// #303: the pointer moved, so its rest starts over, as `FUN_00477131` on `g_mouseInputChanged` [V].
    /// [D]: a box already up follows it to the next row, where `FUN_004770B8` drops a tip [V]; no row, no box.
    pub(super) fn point_quirk(&mut self, at: Option<usize>) {
        self.rest = 0;
        if let (Some(was), Some(now)) = (self.hover, at) {
            self.down = if now == was { self.down } else { now > was };
        }
        self.hover = at;
        self.tip &= at.is_some();
    }

    /// #303: a frame. The box comes up once the pointer has been still on a row for `FUN_00477131`'s
    /// rest, which `ToolTip_Draw` 0x00476E95 calls [V]. [D]: whatever `g_optToolTips` says, since the
    /// box is the only place the explanation is.
    pub(super) fn rest_quirk(&mut self) {
        if self.hover.is_some() && !self.tip {
            self.rest += 1;
            if crate::tooltip::rested(self.rest as u64) {
                (self.tip, self.redraw) = (true, true);
            }
        }
    }

    /// #303: the highlighted bug's explanation box is drawn.
    pub fn quirk_tip_shown(&self) -> bool {
        self.tip && self.hover.is_some()
    }

    pub(super) fn scroll_quirks(&mut self, down: bool) {
        let max = quirk_items().len().saturating_sub(quirk_lay(self.fine).lines);
        self.top = if down { (self.top + 1).min(max) } else { self.top.saturating_sub(1) };
        self.hide_hover();
    }

    /// [D] #276: Up and Down move the highlight a bug at a time, from the edge of the view when
    /// there is none, and scroll to keep it and its group's heading in view.
    pub(super) fn step_quirk(&mut self, down: bool) {
        let items = quirk_items();
        let in_view = || items.iter().skip(self.top).take(quirk_lay(self.fine).lines).filter_map(|it| match it {
            QuirkItem::Bug(i) => Some(*i),
            QuirkItem::Heading(_) => None,
        });
        let last = quirk_rows().len().saturating_sub(1);
        let next = match self.hover {
            Some(i) if down => (i + 1).min(last),
            Some(i) => i.saturating_sub(1),
            None if down => in_view().next().unwrap_or(0),
            None => in_view().last().unwrap_or(0),
        };
        let Some(at) = items.iter().position(|it| *it == QuirkItem::Bug(next)) else { return };
        let first = if at > 0 && matches!(items[at - 1], QuirkItem::Heading(_)) { at - 1 } else { at };
        if first < self.top {
            self.top = first;
        } else if at >= self.top + quirk_lay(self.fine).lines {
            self.top = at + 1 - quirk_lay(self.fine).lines;
        }
        // [D] #303: a key picked the row; its box does not wait.
        (self.hover, self.tip, self.down) = (Some(next), true, down);
    }

    /// [D] issue #107: an arrow that cannot move is not drawn. `Widget_Draw` 0x0040CFD2 has no
    /// such frame [V], only the base and the pressed one, so the end state is ours.
    pub fn quirk_arrows_shown(&self) -> [bool; 2] {
        let max = quirk_items().len().saturating_sub(quirk_lay(self.fine).lines);
        [self.top > 0, self.top < max]
    }

    /// [D] issue #107: which bugs are in view, headings not counted; #153: "Showing", so it does not
    /// read as a range of B-codes. SaveLoad_DrawStatus 0x004149EC shows no position [V], so this is ours.
    pub fn quirk_span(&self) -> String {
        let bugs: Vec<usize> = quirk_items()
            .into_iter()
            .skip(self.top)
            .take(quirk_lay(self.fine).lines)
            .filter_map(|it| match it {
                QuirkItem::Bug(i) => Some(i + 1),
                QuirkItem::Heading(_) => None,
            })
            .collect();
        let total = quirk_rows().len();
        format!("Showing {}-{} of {total}", bugs.first().unwrap_or(&0), bugs.last().unwrap_or(&0))
    }

    /// #153: the line a bug row sits on, when it is in view.
    pub fn quirk_slot(&self, row: usize) -> Option<usize> {
        let at = quirk_items().iter().position(|it| *it == QuirkItem::Bug(row))?;
        (self.top..self.top + quirk_lay(self.fine).lines).contains(&at).then(|| at - self.top)
    }

    /// [D] #276: the box alone, so a press on the words beside it clears no one's picks.
    pub fn parent_hit(fine: bool) -> Rect {
        // [D] #276: drawn fine the box is 6 of the frame's pixels; the press reaches 4 up and left of it.
        let (pad, n) = (if fine { 4 } else { 0 }, QUIRK_BOX / fine_k(fine));
        Rect::new(QUIRK_PARENT.0 - pad, QUIRK_PARENT.1 - pad, n + pad, n + pad)
    }

    /// [D] #303: the box for the bug on line `slot`, in the pixels it is drawn in (the fine plane's
    /// when `fine`), and its lines. `longest` is the widest row in view; `over` as [`quirk_tip_at`].
    /// It stays on the list and the note.
    pub fn quirk_tip(fine: bool, top: usize, slot: usize, longest: i32, over: bool, detail: &str, plain: &Pen) -> (Rect, Vec<String>) {
        let k = fine_k(fine);
        let (r, list, strip) = (Self::quirk_hit(fine, top, slot), Self::quirk_list_area(fine), Self::quirk_strip_area(fine));
        let within = Rect::new(list.x * k, list.y * k, list.w * k, (strip.y + strip.h - list.y) * k);
        let words = plain.wrap_in(Face::Small, detail, TIP_W);
        let row = Rect::new(r.x * k, r.y * k, r.w * k, r.h * k);
        (quirk_tip_at(row, words_x(k, QUIRK_BOX_X) + longest, words.len(), within, over), words)
    }

    /// [D] #276: the rule and the note's lines under it.
    pub fn quirk_strip_area(fine: bool) -> Rect {
        let lay = quirk_lay(fine);
        Rect::new(QUIRK_BOX_X, lay.strip_y, lay.strip_w, 4 + lay.strip_lines as i32 * lay.pitch)
    }

    /// [D] #276: the lines' area; the pointer on a heading or a gap in it keeps the highlight.
    pub fn quirk_list_area(fine: bool) -> Rect {
        let lay = quirk_lay(fine);
        Rect::new(QUIRK_BOX_X, lay.list_y, QUIRK_TEXT_RIGHT - QUIRK_BOX_X, lay.strip_y - lay.list_y)
    }

    /// [D] #276: the whole row takes the press, the box and the words.
    pub fn quirk_hit(fine: bool, top: usize, slot: usize) -> Rect {
        Rect::new(QUIRK_BOX_X, line_y(fine, top, slot), QUIRK_TEXT_RIGHT - QUIRK_BOX_X, quirk_lay(fine).pitch)
    }

    /// #153: the bug under (x, y), as an index into [`quirk_rows`]; a heading is none.
    pub fn quirk_at(fine: bool, top: usize, x: i32, y: i32) -> Option<usize> {
        let items = quirk_items();
        let slot = (0..quirk_lay(fine).lines.min(items.len().saturating_sub(top)))
            .find(|s| OptionsScreen::quirk_hit(fine, top, *s).contains(x, y))?;
        match items[top + slot] {
            QuirkItem::Bug(i) => Some(i),
            QuirkItem::Heading(_) => None,
        }
    }

    pub(super) fn draw_quirks(&self, ctx: &Ctx, canvas: &mut Canvas, pen: &Pen) {
        let ink = &ctx.assets.ink;
        let (hx, hy) = self.page.heading_at();
        const TITLE: &str = "The original game's bugs";
        if !self.fine {
            pen.heading(canvas, hx, hy, TITLE, font::TEXT);
        }

        // [D] #276: every line under the title is `Fntl2_9.pl8`, flat as `CountyStrip_Draw` 0x0040F7D3 draws it.
        let plain = pen.flat();
        let say = |canvas: &mut Canvas, x: i32, y: i32, s: &str, colour: u8| plain.text_in(Face::Small, canvas, x, y, s, colour);
        let wide = |s: &str| plain.width_in(Face::Small, s);

        // [D] #276: drawn fine, a position is doubled and a glyph is not.
        let (fine, lay) = (self.fine, quirk_lay(self.fine));
        let k = fine_k(fine);
        let (px, py) = QUIRK_PARENT;
        let strip = OptionsScreen::quirk_strip_area(fine);
        let area = l2_view::canvas::Clip::new(QUIRK_BOX_X, py - QUIRK_ROW_H - 1, QUIRK_TEXT_RIGHT, strip.y + strip.h);
        if fine {
            canvas.fine_seed(area);
        }
        let span = (self.quirk_arrows_shown() != [false; 2]).then(|| self.quirk_span());
        let on: &mut Canvas = if fine { canvas.fine_plane() } else { canvas };
        let text_x = |box_x: i32| words_x(k, box_x);
        let drop = (lay.pitch * k - QUIRK_ROW_H) / 2;
        if fine {
            // [D] #303: the title at half size as the list, its foot on the "Bugs fixed" line's.
            pen.heading(on, hx * k, hy * k + 12, TITLE, font::TEXT);
        }
        // [D] #276: a list all in view has no position to give.
        if let Some(span) = span {
            say(on, text_x(px), (py - QUIRK_ROW_H - 1) * k, &span, font::TEXT);
        }
        check_box(on, px * k, py * k, quirk_parent_tick(ctx.game), self.hover_parent);
        say(on, text_x(px), py * k, &format!("Bugs fixed: {}", quirk_fixes_word(ctx.game, false)), font::TEXT);

        let room = QUIRK_TEXT_RIGHT * k - text_x(QUIRK_BOX_X);
        let rows = quirk_rows();
        let (mut tip, mut longest) = (None, 0);
        for (slot, item) in quirk_items().into_iter().skip(self.top).take(quirk_lay(fine).lines).enumerate() {
            let y = line_y(fine, self.top, slot) * k + drop;
            let i = match item {
                QuirkItem::Bug(i) => i,
                QuirkItem::Heading(section) => {
                    let end = say(on, QUIRK_BOX_X * k, y, section.heading(), QUIRK_HEADING_INK);
                    on.fill_rect(end + 4, y + 6, QUIRK_TEXT_RIGHT * k - end - 4, 1, QUIRK_HEADING_INK);
                    continue;
                }
            };
            let row = &rows[i];
            let lit = self.hover == Some(i);
            // [D] #300: a box that does not answer a click does not light under the pointer.
            let box_lit = lit && !quirk_locked(*row, ctx.game);
            check_box(on, QUIRK_BOX_X * k, y, u8::from(quirk_ticked(*row, ctx.game)), box_lit);
            let lock = if quirk_fixed_online(*row, ctx.game) { QUIRK_LOCK } else { "" };
            let line = quirk_line(quirk_summary(*row), lock, room, wide);
            say(on, text_x(QUIRK_BOX_X), y, &line, if lit { font::HIGHLIGHT } else { font::TEXT });
            longest = longest.max(wide(&line));
            if lit && self.tip {
                tip = Some((slot, quirk_strip(*row)));
            }
        }

        on.fill_rect(strip.x * k, strip.y * k, (QUIRK_TEXT_RIGHT - strip.x) * k, 1, font::TEXT);
        let lines = plain.wrap_in(Face::Small, quirk_note(ctx.game), strip.w * k);
        for (n, line) in lines.iter().take(lay.strip_lines).enumerate() {
            say(on, strip.x * k, (strip.y + 4 + n as i32 * lay.pitch) * k + drop, line, font::TEXT);
        }
        if let Some((slot, detail)) = tip {
            let (at, words) = OptionsScreen::quirk_tip(fine, self.top, slot, longest, self.down, &detail, &plain);
            draw_quirk_tip(on, &plain, at, &words);
        }
        if fine {
            canvas.fine_claim(area);
        }

        let shown = self.quirk_arrows_shown();
        for (i, (x, y, frame)) in QUIRK_SCROLL.into_iter().enumerate().filter(|(i, _)| shown[*i]) {
            if !pen.system_frame(canvas, frame + usize::from(self.press.is_pressed(i)), x, y) {
                shell::button_recess(canvas, x, y, WIDGET, WIDGET);
            }
        }

        if ctx.game.prefs.debug_overlay {
            l2_view::text::draw(canvas, QUIRK_PARENT.0, 0x1C4, "OURS: THE ORIGINAL HAS NO SUCH PAGE. SEE DOCS/BUGS.MD", ink.dim);
        }
    }
}

fn check_box(canvas: &mut Canvas, x: i32, y: i32, state: u8, hover: bool) {
    // [D] C283: an outline, dark when ticked, as a check box reads on the parchment.
    let edge = if hover { font::HIGHLIGHT } else { font::TEXT };
    let n = QUIRK_BOX;
    for (rx, ry, w, h) in [(x, y, n, 1), (x, y + n - 1, n, 1), (x, y, 1, n), (x + n - 1, y, 1, n)] {
        canvas.fill_rect(rx, ry, w, h, edge);
    }
    match state {
        1 => canvas.fill_rect(x + 2, y + 2, n - 4, n - 4, font::TEXT),
        2 => canvas.fill_rect(x + 2, y + n / 2 - 1, n - 4, 2, font::TEXT),
        _ => {}
    }
}
