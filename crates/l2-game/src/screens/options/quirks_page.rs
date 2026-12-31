//! [D] C283, #153, #276, C444: the bugs page's list, its two choices and the pane that explains a row. The original has no such page; the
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
/// [D] C444: the two choices, on the title's line: every plain bug fixed, or the whole original.
const CHOICE: [(i32, i32); 2] = [(0xE0, 0x6C), (0x154, 0xCC)];
const CHOICE_Y: i32 = 0x34;
const CHOICE_H: i32 = 20;
pub const CHOICE_WORDS: [&str; 2] = ["Fix the bugs", "Keep every original bug"];
/// [D] issue #110: a row's text stops 8 px short of the arrows' and OK's column.
pub const QUIRK_TEXT_RIGHT: i32 = QUIRK_SCROLL[0].0 - 8;
/// [D] #153, C444: the pane with no row pointed at.
pub const QUIRK_NOTE: [&str; 3] = [
    "A tick means the original's bug is fixed. Point at a line to read what it does.",
    "Bugs are fixed unless you keep them. Untick a line to have that bug back.",
    "Rule changes also alter how the game plays, so Classic leaves them off and Enhanced turns some on.",
];
/// [D] #300: a network game's rule rows are the host's and do not answer a click.
pub const QUIRK_NOTE_ONLINE: [&str; 3] = [
    "A tick means the original's bug is fixed. Point at a line to read what it does.",
    "Everyone in a network game plays with the host's choices.",
    "You can still change the lines under Screen and sound. They are yours alone.",
];
/// [D] #300: a network game carried on alone.
pub const QUIRK_NOTE_ALONE: [&str; 3] = [
    "A tick means the original's bug is fixed. Point at a line to read what it does.",
    "This game keeps the choices it was played with on the network.",
    "A new game uses your own.",
];
/// [D] issue #110: in a network game a locked row keeps this and gives up the end of its summary.
pub const QUIRK_LOCK: &str = "  (fixed online)";
pub const TITLE: &str = "Original bugs";
const PANE_PAD: i32 = 6;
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

/// [D] #303, C444: the pane's words for one bug: its line, the original's behaviour, the fix, why it is on or off, its code in `docs/bugs.md`.
pub fn quirk_words(row: QuirkRow) -> [String; 5] {
    let (was, fixed) = quirk_detail(row).split_once(" Fixed: ").unwrap_or((quirk_detail(row), ""));
    [
        quirk_summary(row).into(),
        format!("In the original: {was}"),
        format!("With the fix: {fixed}"),
        quirk_why(row).into(),
        format!("Bug number {}", row.entry),
    ]
}

/// [D] #276: a press or Space on a row.
pub(super) fn toggle_quirk(i: usize, game: &mut crate::Game) {
    let row = quirk_rows()[i];
    let now = quirk_reproduced(row, game);
    set_quirk(row, !now, game);
}

/// [D] #276, C444: the list's measures in the frame's pixels. `gap` is the clear rows above a group
/// heading that is not the first line in view; `right` where a row ends; `arrows` the scroll arrows' x.
pub struct QuirkLay {
    pitch: i32,
    gap: i32,
    pub lines: usize,
    right: i32,
    arrows: i32,
    pane: Rect,
}

const LIST_Y: i32 = 0x54;
/// [D] #276: one glyph pixel to a frame pixel; `Fntl2_9.pl8`'s 14 rows at a pitch of 13. The pane is under the list.
const PLAIN: QuirkLay = QuirkLay {
    pitch: QUIRK_ROW_H,
    gap: 4,
    lines: QUIRK_ROWS,
    right: QUIRK_TEXT_RIGHT,
    arrows: QUIRK_SCROLL[0].0,
    pane: Rect::new(QUIRK_BOX_X, 0x128, QUIRK_TEXT_RIGHT - QUIRK_BOX_X, 0x88),
};
/// [D] #276, #371: on C291's fine plane, half size with every glyph pixel: 14 rows at a pitch of 20 of the plane's,
/// 10 of the frame's. The pane is beside the list, at full size.
const FINE: QuirkLay = QuirkLay {
    pitch: 10,
    gap: 2,
    lines: QUIRK_ROWS_FINE,
    right: 0x12C,
    arrows: 0x130,
    pane: Rect::new(0x154, LIST_Y, QUIRK_TEXT_RIGHT - 0x154, 0x158),
};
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
    LIST_Y + slot as i32 * lay.pitch + gaps as i32 * lay.gap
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
        }
    }

    /// [D] C444: the arrows stand beside the list, which is narrower drawn fine.
    pub fn quirk_scroll(fine: bool) -> [(i32, i32, usize); 2] {
        // Drawn fine the choices reach over the arrows' column.
        let down = if fine { LIST_Y - QUIRK_SCROLL[0].1 } else { 0 };
        QUIRK_SCROLL.map(|(_, y, frame)| (quirk_lay(fine).arrows, y + down, frame))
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
        self.hover = Some(next);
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

    /// [D] C444: the choice at `i` of [`CHOICE_WORDS`].
    pub fn choice_hit(i: usize) -> Rect {
        Rect::new(CHOICE[i].0, CHOICE_Y, CHOICE[i].1, CHOICE_H)
    }

    /// [D] C444: where a row is explained; the pointer on it keeps the highlight.
    pub fn quirk_pane(fine: bool) -> Rect {
        quirk_lay(fine).pane
    }

    /// [D] C444: the pane's lines, a blank one between paragraphs.
    pub fn quirk_pane_lines(fine: bool, words: &[String], plain: &Pen) -> Vec<String> {
        let w = quirk_lay(fine).pane.w - 2 * PANE_PAD;
        let paragraphs: Vec<Vec<String>> = words.iter().map(|s| plain.wrap_in(Face::Small, s, w)).collect();
        // Under the list there is no room for the blank lines.
        paragraphs.join(&if fine { vec![String::new()] } else { vec![] }[..])
    }

    /// [D] #276: the lines' area; the pointer on a heading or a gap in it keeps the highlight.
    pub fn quirk_list_area(fine: bool) -> Rect {
        let lay = quirk_lay(fine);
        let headings = l2_kingdom::Section::ALL.len() as i32 - 1;
        Rect::new(QUIRK_BOX_X, LIST_Y, lay.right - QUIRK_BOX_X, lay.lines as i32 * lay.pitch + headings * lay.gap)
    }

    /// [D] #276: the whole row takes the press, the box and the words.
    pub fn quirk_hit(fine: bool, top: usize, slot: usize) -> Rect {
        Rect::new(QUIRK_BOX_X, line_y(fine, top, slot), quirk_lay(fine).right - QUIRK_BOX_X, quirk_lay(fine).pitch)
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
        let (hx, hy) = self.page.heading_at();
        pen.heading(canvas, hx, hy, TITLE, font::TEXT);

        // [D] #276: every line under the title is `Fntl2_9.pl8`, flat as `CountyStrip_Draw` 0x0040F7D3 draws it.
        let plain = pen.flat();
        self.draw_choices(ctx, canvas, &plain);
        self.draw_pane(ctx, canvas, &plain);
        self.draw_list(ctx, canvas, &plain);

        let shown = self.quirk_arrows_shown();
        for (i, (x, y, frame)) in OptionsScreen::quirk_scroll(self.fine).into_iter().enumerate().filter(|(i, _)| shown[*i]) {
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

    /// [D] #303, C444: the highlighted bug explained, or the page.
    fn draw_pane(&self, ctx: &Ctx, canvas: &mut Canvas, plain: &Pen) {
        let r = quirk_lay(self.fine).pane;
        shell::inset_rect(canvas, r.x, r.y, r.w, r.h);
        let words = match self.hover {
            Some(i) => quirk_words(quirk_rows()[i]).to_vec(),
            None => {
                let mut words = quirk_note(ctx.game).map(String::from).to_vec();
                words.push(quirk_counts(ctx.game));
                words
            }
        };
        for (n, line) in OptionsScreen::quirk_pane_lines(self.fine, &words, plain).iter().enumerate() {
            plain.text_in(Face::Small, canvas, r.x + PANE_PAD, r.y + PANE_PAD + n as i32 * QUIRK_ROW_H, line, font::TEXT);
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
        let (text_x, right) = (words_x(k, QUIRK_BOX_X), lay.right * k);
        let rows = quirk_rows();
        for (slot, item) in quirk_items().into_iter().skip(self.top).take(lay.lines).enumerate() {
            let top = line_y(fine, self.top, slot) * k;
            let y = top + drop;
            let i = match item {
                QuirkItem::Bug(i) => i,
                QuirkItem::Heading(section) => {
                    let end = say(on, QUIRK_BOX_X * k, y, section.heading(), QUIRK_HEADING_INK);
                    on.fill_rect(end + 4, y + 6, right - end - 4, 1, QUIRK_HEADING_INK);
                    continue;
                }
            };
            let row = &rows[i];
            if self.hover == Some(i) {
                shell::inset_rect(on, text_x - 3, top, right - text_x + 3, lay.pitch * k);
            }
            check_box(on, QUIRK_BOX_X * k, y, quirk_ticked(*row, ctx.game));
            let lock = if quirk_fixed_online(*row, ctx.game) { QUIRK_LOCK } else { "" };
            let line = quirk_line(quirk_summary(*row), lock, right - text_x, |s| plain.width_in(Face::Small, s));
            say(on, text_x, y, &line, font::TEXT);
        }
        if fine {
            canvas.fine_claim(area);
        }
    }
}

fn check_box(canvas: &mut Canvas, x: i32, y: i32, ticked: bool) {
    // [D] C283: an outline, dark when ticked, as a check box reads on the parchment.
    let n = QUIRK_BOX;
    for (rx, ry, w, h) in [(x, y, n, 1), (x, y + n - 1, n, 1), (x, y, 1, n), (x + n - 1, y, 1, n)] {
        canvas.fill_rect(rx, ry, w, h, font::TEXT);
    }
    if ticked {
        canvas.fill_rect(x + 2, y + 2, n - 4, n - 4, font::TEXT);
    }
}
