//! [D] C283, #153, #276, C444: the bugs page's list, its two choices and the box that explains the row pointed at. The original has no such page; the
//! layout is ours and the faces are its own.
use super::*;
use crate::input::Rect;
use crate::screen::Ctx;
use crate::shell::{self, font, Face, Pen};
use l2_view::Canvas;

/// [D] #276: the rows of a `Fntl2_9.pl8` glyph, so a descender stays clear of the next line.
pub(in crate::screens) const QUIRK_ROW_H: i32 = 14;
const QUIRK_BOX_X: i32 = 0x20;
/// [D] C283, #276: the drawn box; the press is the whole row, [`OptionsScreen::quirk_hit`].
const QUIRK_BOX: i32 = 12;
pub const QUIRK_LIST_X: i32 = QUIRK_BOX_X + 17;
/// [D] C444: the two choices, on the title's line: every plain bug fixed, or the whole original.
const CHOICE: [(i32, i32); 2] = [(0xE0, 0x6C), (0x154, 0xCC)];
const CHOICE_Y: i32 = 0x34;
const CHOICE_H: i32 = 20;
pub const CHOICE_WORDS: [&str; 2] = ["Fix the bugs", "Keep every original bug"];
/// [D] issue #110: a row's text stops 8 px short of the arrows' and OK's column.
pub const QUIRK_TEXT_RIGHT: i32 = QUIRK_SCROLL[0].0 - 8;
/// [D] issue #110: in a network game a locked row keeps this and gives up the end of its summary.
pub const QUIRK_LOCK: &str = "  (fixed online)";
pub const TITLE: &str = "Original bugs";
/// [D] C444: from the tip's outline to its text, and the clear rows between its parts, in the list's pixels.
pub(in crate::screens) const TIP_PAD: i32 = 6;
const TIP_GAP: i32 = 5;
/// [D] #276: the group headings' ink, which no row is drawn in: index 4 is (0, 0, 0x20) in
/// `Base01.256`, `T32_bat1.256` and `T32_stn1.256` [V], the campaign's, the battle's and the siege's.
const QUIRK_HEADING_INK: u8 = 0x04;

/// [D] issue #110, #276: `summary` with `lock` after it, the summary cut to `...` until it fits in
/// `room`. #303, C444: a row is a sentence, and nothing on the page shows its code.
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

/// [D] C444: the tip's words for one bug: the original's behaviour, the fix, a rule change's [`quirk_why`].
pub fn quirk_words(row: QuirkRow) -> Vec<String> {
    let (was, fixed) = quirk_detail(row).split_once(" Fixed: ").unwrap_or((quirk_detail(row), ""));
    let mut words = vec![format!("In the original: {was}"), format!("With the fix: {fixed}")];
    words.extend(quirk_why(row));
    words
}

/// [D] #276, C444: a press or Space on a row or a group's heading.
pub(super) fn toggle_item(item: QuirkItem, game: &mut crate::Game) {
    match item {
        QuirkItem::Heading(section) => toggle_group(section, game),
        QuirkItem::Bug(i) => {
            let row = quirk_rows()[i];
            let now = quirk_reproduced(row, game);
            set_quirk(row, !now, game);
        }
    }
}

/// [D] #276, C444: the list's measures in the frame's pixels. `gap` is the clear rows above a group
/// heading that is not the first of its column; `lines` and `w` are one column's, `cols` the columns' x.
pub struct QuirkLay {
    y: i32,
    pub pitch: i32,
    gap: i32,
    pub lines: usize,
    w: i32,
    cols: &'static [i32],
}

impl QuirkLay {
    /// The lines in view.
    pub fn view(&self) -> usize {
        self.lines * self.cols.len()
    }
}

/// [D] #276: one glyph pixel to a frame pixel; `Fntl2_9.pl8`'s 14 rows.
const PLAIN: QuirkLay =
    QuirkLay { y: 0x54, pitch: QUIRK_ROW_H, gap: 4, lines: QUIRK_ROWS, w: QUIRK_TEXT_RIGHT - QUIRK_BOX_X, cols: &[QUIRK_BOX_X] };
/// [D] #276, #371: on C291's fine plane, half size with every glyph pixel: 14 rows at a pitch of 20 of the plane's,
/// 10 of the frame's.
const FINE: QuirkLay = QuirkLay { y: 0x4C, pitch: 10, gap: 2, lines: QUIRK_ROWS_FINE, w: 0x10C, cols: &[QUIRK_BOX_X, 0x138] };
/// [D] #276, #639: the list is drawn fine only where half a frame pixel is whole screen pixels.
pub fn quirk_fine(assets: &crate::game::Assets) -> bool {
    l2_view::fine::Ratio::zoomed(assets.window_scale) == l2_view::fine::Ratio::FINE
}

pub fn quirk_lay(fine: bool) -> &'static QuirkLay {
    if fine { &FINE } else { &PLAIN }
}

/// [D] #276: the drawn pixels to one of the frame's.
pub(in crate::screens) fn fine_k(fine: bool) -> i32 {
    if fine { l2_view::fine::FINE as i32 } else { 1 }
}

/// [D] #276: where the words beside a box at `box_x` start; drawn fine (`k` 2) a position is doubled and the box is not.
fn words_x(k: i32, box_x: i32) -> i32 {
    box_x * k + QUIRK_LIST_X - QUIRK_BOX_X
}

/// [D] C444: the lines in the first column: a whole list breaks at a group's heading.
fn first_column(lay: &QuirkLay, items: &[QuirkItem]) -> usize {
    let all = items.len();
    let breaks = |i: &usize| matches!(items[*i], QuirkItem::Heading(_)) && all - i <= lay.lines;
    if lay.cols.len() == 2 && all <= lay.view() {
        return (1..all.min(lay.lines + 1)).rev().find(breaks).unwrap_or(lay.lines);
    }
    lay.lines
}

/// [D] #276, C444: line `slot`'s place with line `top` first in view.
fn line_at(fine: bool, top: usize, slot: usize) -> (i32, i32) {
    let (lay, items) = (quirk_lay(fine), quirk_items());
    let first = first_column(lay, &items);
    let (col, slot, top) = if slot < first { (0, slot, top) } else { (1, slot - first, top + first) };
    let gaps = items.iter().skip(top + 1).take(slot).filter(|it| matches!(it, QuirkItem::Heading(_))).count();
    (lay.cols[col.min(lay.cols.len() - 1)], lay.y + slot as i32 * lay.pitch + gaps as i32 * lay.gap)
}

/// [D] C444: the tip's width and height round `words` wrapped to `room`, and its lines, each with its y.
pub(in crate::screens) fn quirk_tip_text(words: &[String], plain: &Pen, room: i32) -> (i32, i32, Vec<(i32, String)>) {
    let (mut lines, mut y) = (Vec::new(), TIP_PAD);
    for part in words {
        for line in plain.wrap_in(Face::Small, part, room) {
            lines.push((y, line));
            y += QUIRK_ROW_H;
        }
        y += TIP_GAP;
    }
    let w = lines.iter().map(|(_, s)| plain.width_in(Face::Small, s)).max().unwrap_or(0) + 2 * TIP_PAD;
    (w, y - TIP_GAP + TIP_PAD, lines)
}

/// [D] #276: a tip `h` high under its row, or over it where the foot is too near.
pub(in crate::screens) fn tip_y(top: i32, under: i32, h: i32, foot: i32) -> i32 {
    if under + 2 + h <= foot { under + 2 } else { top - 2 - h }
}

/// [D] C444: the plate and the lines of [`quirk_tip_text`]; `k` drawn pixels to one of the frame's.
pub(in crate::screens) fn draw_quirk_tip(on: &mut Canvas, plain: &Pen, r: Rect, lines: &[(i32, String)], k: i32) {
    crate::tooltip::plate(on, r, k);
    for (y, line) in lines {
        plain.text_in(Face::Small, on, r.x + TIP_PAD, r.y + y, line, font::TEXT);
    }
}

impl OptionsScreen {
    pub fn quirk_top(&self) -> usize {
        self.top
    }

    /// #276: the highlighted bug, an index into [`quirk_rows`].
    pub fn quirk_highlight(&self) -> Option<usize> {
        self.hover.and_then(|it| match it {
            QuirkItem::Bug(i) => Some(i),
            QuirkItem::Heading(_) => None,
        })
    }

    /// C444: the highlighted line, a bug or a group's heading.
    pub fn quirk_line_lit(&self) -> Option<QuirkItem> {
        self.hover
    }

    /// [D] #276: the window's size picks the layout; a list that grew keeps its end in view.
    pub(super) fn fit_quirks(&mut self, assets: &crate::game::Assets) {
        self.fine = quirk_fine(assets);
        self.top = self.top.min(quirk_items().len().saturating_sub(quirk_lay(self.fine).view()));
        self.hide_hover();
    }

    /// [D] #276: no box for a row out of view.
    fn hide_hover(&mut self) {
        if self.hover.is_some_and(|it| self.item_slot(it).is_none()) {
            self.hover = None;
        }
    }

    pub(super) fn scroll_quirks(&mut self, down: bool) {
        let max = quirk_items().len().saturating_sub(quirk_lay(self.fine).view());
        self.top = if down { (self.top + 1).min(max) } else { self.top.saturating_sub(1) };
        self.hide_hover();
    }

    /// [D] C444: after the wheel the row under the pointer is another.
    pub(super) fn point_again(&mut self) {
        if let Some((x, y)) = self.pointer {
            self.hover = OptionsScreen::quirk_at(self.fine, self.top, x, y);
        }
    }

    /// [D] #276, C444: Up and Down move the highlight a line at a time, from the edge of the view when
    /// there is none, and scroll to keep it and its group's heading in view.
    pub(super) fn step_quirk(&mut self, down: bool) {
        let items = quirk_items();
        let last = items.len().saturating_sub(1);
        let at = match self.hover.and_then(|lit| items.iter().position(|it| *it == lit)) {
            Some(i) if down => (i + 1).min(last),
            Some(i) => i.saturating_sub(1),
            None if down => self.top,
            None => (self.top + quirk_lay(self.fine).view() - 1).min(last),
        };
        let first = if at > 0 && matches!(items[at - 1], QuirkItem::Heading(_)) { at - 1 } else { at };
        if first < self.top {
            self.top = first;
        } else if at >= self.top + quirk_lay(self.fine).view() {
            self.top = at + 1 - quirk_lay(self.fine).view();
        }
        self.hover = Some(items[at]);
    }

    /// [D] issue #107: an arrow that cannot move is not drawn. `Widget_Draw` 0x0040CFD2 has no
    /// such frame [V], only the base and the pressed one, so the end state is ours.
    pub fn quirk_arrows_shown(&self) -> [bool; 2] {
        let max = quirk_items().len().saturating_sub(quirk_lay(self.fine).view());
        [self.top > 0, self.top < max]
    }

    /// #153: the line a bug row sits on, when it is in view.
    pub fn quirk_slot(&self, row: usize) -> Option<usize> {
        self.item_slot(QuirkItem::Bug(row))
    }

    fn item_slot(&self, item: QuirkItem) -> Option<usize> {
        let at = quirk_items().iter().position(|it| *it == item)?;
        (self.top..self.top + quirk_lay(self.fine).view()).contains(&at).then(|| at - self.top)
    }

    /// [D] C444: the choice at `i` of [`CHOICE_WORDS`].
    pub fn choice_hit(i: usize) -> Rect {
        Rect::new(CHOICE[i].0, CHOICE_Y, CHOICE[i].1, CHOICE_H)
    }

    /// [D] #276: the columns' area, drawn fine as one.
    pub fn quirk_list_area(fine: bool) -> Rect {
        let lay = quirk_lay(fine);
        let headings = if fine { 3 } else { l2_kingdom::Section::ALL.len() as i32 - 1 };
        let right = lay.cols[lay.cols.len() - 1] + lay.w;
        Rect::new(QUIRK_BOX_X, lay.y, right - QUIRK_BOX_X, lay.lines as i32 * lay.pitch + headings * lay.gap)
    }

    /// [D] #276: the whole row takes the press, the box and the words.
    pub fn quirk_hit(fine: bool, top: usize, slot: usize) -> Rect {
        let ((x, y), lay) = (line_at(fine, top, slot), quirk_lay(fine));
        Rect::new(x, y, lay.w, lay.pitch)
    }

    /// [D] C444: the explanation of the row in `slot`: its box and its lines, each with its y, in the list's pixels. It is as
    /// big as its text, beside the row over the other column, or under the row (over it at the foot) where there is one.
    pub fn quirk_tip(fine: bool, top: usize, slot: usize, words: &[String], plain: &Pen) -> (Rect, Vec<(i32, String)>) {
        let (k, lay) = (fine_k(fine), quirk_lay(fine));
        let (row, list) = (OptionsScreen::quirk_hit(fine, top, slot), OptionsScreen::quirk_list_area(fine));
        // A single column's tip starts at the words and ends with the row, short of the arrows and OK.
        let indent = if lay.cols.len() == 1 { words_x(k, 0) } else { 0 };
        let room = lay.w * k - indent - 2 * TIP_PAD;
        let (w, h, lines) = quirk_tip_text(words, plain, room);
        let (top, foot) = (row.y * k, (list.y + list.h) * k);
        let (x, y) = match lay.cols {
            [_, second] if row.x < *second => (second * k, top.min(foot - h)),
            [_, second] => (second * k - 2 * TIP_PAD - w, top.min(foot - h)),
            _ => (words_x(k, row.x), tip_y(top, top + row.h, h, foot)),
        };
        (Rect::new(x, y, w, h), lines)
    }

    /// #153, C444: the line under (x, y).
    pub fn quirk_at(fine: bool, top: usize, x: i32, y: i32) -> Option<QuirkItem> {
        let items = quirk_items();
        let slot = (0..quirk_lay(fine).view().min(items.len().saturating_sub(top)))
            .find(|s| OptionsScreen::quirk_hit(fine, top, *s).contains(x, y))?;
        Some(items[top + slot])
    }

    pub(super) fn draw_quirks(&self, ctx: &Ctx, canvas: &mut Canvas, pen: &Pen) {
        let (hx, hy) = self.page.heading_at();
        pen.heading(canvas, hx, hy, TITLE, font::TEXT);

        // [D] #276: every line under the title is `Fntl2_9.pl8`, flat as `CountyStrip_Draw` 0x0040F7D3 draws it.
        let plain = pen.flat();
        self.draw_choices(ctx, canvas, &plain);
        self.draw_list(ctx, canvas, &plain);

        let shown = self.quirk_arrows_shown();
        for (i, (x, y, frame)) in QUIRK_SCROLL.into_iter().enumerate().filter(|(i, _)| shown[*i]) {
            if !pen.system_frame(canvas, frame + usize::from(self.press.is_pressed(i)), x, y) {
                shell::button_recess(canvas, x, y, WIDGET, WIDGET);
            }
        }

        if ctx.game.prefs.debug_overlay {
            l2_view::text::draw(canvas, QUIRK_BOX_X, 0x1C4, "OURS: THE ORIGINAL HAS NO SUCH PAGE. SEE DOCS/BUGS.MD", ctx.assets.ink.dim);
        }
    }

    /// [D] C444: the choice in force is drawn pressed in, its words a pixel lower.
    fn draw_choices(&self, ctx: &Ctx, canvas: &mut Canvas, plain: &Pen) {
        let on = quirk_choice(ctx.game);
        for (i, words) in CHOICE_WORDS.into_iter().enumerate() {
            let (r, down) = (OptionsScreen::choice_hit(i), on == Some(i));
            for k in 0..2 {
                let (x, y, w, h) = (r.x + k, r.y + k, r.w - 2 * k, r.h - 2 * k);
                if down { shell::inset_rect(canvas, x, y, w, h) } else { shell::bevel_rect(canvas, x, y, w, h) }
            }
            let x = r.x + (r.w - plain.width_in(Face::Small, words)) / 2;
            plain.text_in(Face::Small, canvas, x + i32::from(down), r.y + 4 + i32::from(down), words, font::TEXT);
        }
    }

    fn draw_list(&self, ctx: &Ctx, canvas: &mut Canvas, plain: &Pen) {
        // [D] #276: drawn fine, a position is doubled and a glyph is not.
        let (fine, lay) = (self.fine, quirk_lay(self.fine));
        let k = fine_k(fine);
        let list = OptionsScreen::quirk_list_area(fine);
        let area = l2_view::canvas::Clip::new(list.x, list.y, list.x + list.w, list.y + list.h);
        if fine {
            canvas.fine_seed(area);
        }
        let on: &mut Canvas = if fine { canvas.fine_plane() } else { canvas };
        let say = |on: &mut Canvas, x: i32, y: i32, s: &str, colour: u8| plain.text_in(Face::Small, on, x, y, s, colour);
        let drop = (lay.pitch * k - QUIRK_ROW_H) / 2;
        let rows = quirk_rows();
        for (slot, item) in quirk_items().into_iter().skip(self.top).take(lay.view()).enumerate() {
            let (x, top) = line_at(fine, self.top, slot);
            let (text_x, right, top) = (words_x(k, x), (x + lay.w) * k, top * k);
            let y = top + drop;
            if self.hover == Some(item) {
                shell::inset_rect(on, text_x - 3, top, right - text_x + 3, lay.pitch * k);
            }
            let i = match item {
                QuirkItem::Bug(i) => i,
                QuirkItem::Heading(section) => {
                    check_box(on, x * k, y, group_ticked(section, ctx.game));
                    let end = say(on, text_x, y, section.heading(), QUIRK_HEADING_INK);
                    on.fill_rect(end + 4, y + 6, right - end - 4, 1, QUIRK_HEADING_INK);
                    continue;
                }
            };
            let row = &rows[i];
            check_box(on, x * k, y, Some(quirk_ticked(*row, ctx.game)));
            let lock = if quirk_fixed_online(*row, ctx.game) { QUIRK_LOCK } else { "" };
            let line = quirk_line(quirk_summary(*row), lock, right - text_x, |s| plain.width_in(Face::Small, s));
            say(on, text_x, y, &line, font::TEXT);
        }
        if let Some((i, slot)) = self.quirk_highlight().and_then(|i| Some((i, self.quirk_slot(i)?))) {
            let (r, lines) = OptionsScreen::quirk_tip(fine, self.top, slot, &quirk_words(rows[i]), plain);
            draw_quirk_tip(on, plain, r, &lines, k);
        }
        if fine {
            canvas.fine_claim(area);
        }
    }
}

/// [D] C283: an outline, dark when ticked, as a check box reads on the parchment; C444: a bar across it for part of a group.
fn check_box(canvas: &mut Canvas, x: i32, y: i32, ticked: Option<bool>) {
    let n = QUIRK_BOX;
    for (rx, ry, w, h) in [(x, y, n, 1), (x, y + n - 1, n, 1), (x, y, 1, n), (x + n - 1, y, 1, n)] {
        canvas.fill_rect(rx, ry, w, h, font::TEXT);
    }
    match ticked {
        Some(true) => canvas.fill_rect(x + 2, y + 2, n - 4, n - 4, font::TEXT),
        Some(false) => {}
        None => canvas.fill_rect(x + 2, y + n / 2 - 1, n - 4, 2, font::TEXT),
    }
}
