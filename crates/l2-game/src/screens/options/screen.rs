#![allow(unused_imports)]
use super::*;
use super::page::*;
use super::words::*;
use l2_view::Canvas;
use crate::game::PRESENTATION;
use crate::input::{Event, Key, Rect};
use crate::press::{Kind, Press, Widget};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::shell::{self, font, Pen};


const QUIRK_ROW_H: i32 = 16;
const QUIRK_LIST_X: i32 = 0x30;
/// [D] #153: one row lower than C283's 0x70, for [`QUIRK_NOTE`] above the parent line.
const QUIRK_LIST_Y: i32 = 0x80;
const QUIRK_BOX_X: i32 = 0x20;
const QUIRK_PARENT: (i32, i32) = (0x20, 0x68);
const QUIRK_NOTE_AT: (i32, i32) = (0x20, 0x52);
/// [D] #153: the default, said once in a player's words.
pub const QUIRK_NOTE: &str = "Unticked bugs play as in the original game. Tick one to fix it.";
/// [D] #300: a network game's rule rows are the host's and do not answer a click.
pub const QUIRK_NOTE_ONLINE: &str = "The host's fixes apply. Only Screen and sound rows can change.";
/// [D] #300: a network game carried on alone.
pub const QUIRK_NOTE_ALONE: &str = "This game keeps its network fixes. A new game uses your own.";
const QUIRK_BOX: i32 = 12;
/// [D] issue #110: a row's text stops 8 px short of the arrows' and OK's column.
pub const QUIRK_TEXT_RIGHT: i32 = QUIRK_SCROLL[0].0 - 8;
/// [D] issue #110: in a network game a locked row keeps this and gives up the end of its summary.
pub const QUIRK_LOCK: &str = "  (fixed online)";

/// [D] issue #110: `entry  summary` with `lock` after it, the summary cut to `...` until it fits in `room`.
pub fn quirk_line(entry: &str, summary: &str, lock: &str, room: i32, width: impl Fn(&str) -> i32) -> String {
    let whole = format!("{entry}  {summary}{lock}");
    if width(&whole) <= room {
        return whole;
    }
    let mut cut: Vec<char> = summary.chars().collect();
    while cut.pop().is_some() {
        let kept: String = cut.iter().collect();
        let line = format!("{entry}  {}...{lock}", kept.trim_end_matches([' ', ',']));
        if width(&line) <= room {
            return line;
        }
    }
    format!("{entry}{lock}")
}

pub struct OptionsScreen {
    page: Page,
    hover: Option<usize>,
    hover_parent: bool,
    top: usize,
    /// **`Widget_Test`'s per-record state for the page's table** — the press
    /// timer at `+0x0D` that holds the pressed frame up and fires the handler
    /// when it runs out. See [`Row::kind`].
    press: Press,
}

impl OptionsScreen {
    pub fn new(page: Page) -> OptionsScreen {
        OptionsScreen { page, hover: None, hover_parent: false, top: 0, press: Press::new() }
    }

    pub fn quirk_top(&self) -> usize {
        self.top
    }

    fn scroll_quirks(&mut self, down: bool) {
        let max = quirk_items().len().saturating_sub(QUIRK_ROWS);
        self.top = if down { (self.top + 1).min(max) } else { self.top.saturating_sub(1) };
    }

    /// [D] issue #107: an arrow that cannot move is not drawn. `Widget_Draw` 0x0040CFD2 has no
    /// such frame [V], only the base and the pressed one, so the end state is ours.
    pub fn quirk_arrows_shown(&self) -> [bool; 2] {
        let max = quirk_items().len().saturating_sub(QUIRK_ROWS);
        [self.top > 0, self.top < max]
    }

    /// [D] issue #107: a hidden arrow takes no press; its record stays so the indices hold.
    pub fn widgets(&self) -> Vec<Widget> {
        let mut table = self.page.widgets();
        if self.page.is_quirks() {
            for (w, shown) in table.iter_mut().zip(self.quirk_arrows_shown()) {
                if !shown {
                    w.rect = Rect::new(w.rect.x, w.rect.y, 0, 0);
                }
            }
        }
        table
    }

    /// [D] issue #107: which bugs are in view, headings not counted; #153: "Showing", so it does not
    /// read as a range of B-codes. SaveLoad_DrawStatus 0x004149EC shows no position [V], so this is ours.
    pub fn quirk_span(&self) -> String {
        let bugs: Vec<usize> = quirk_items()
            .into_iter()
            .skip(self.top)
            .take(QUIRK_ROWS)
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
        (self.top..self.top + QUIRK_ROWS).contains(&at).then(|| at - self.top)
    }

    pub fn page(&self) -> Page {
        self.page
    }

    /// `Widget_Draw` adds one to the record's frame while `+0x0D` is non-zero,
    /// which for a kind-5 row is the whole twenty frames between the press and
    /// the toggle — and the timer is each record's own, so two rows pressed a
    /// moment apart are both down.
    pub fn pressed_rows(&self) -> Vec<usize> {
        (0..self.page.rows().len()).filter(|&i| self.press.is_pressed(i)).collect()
    }

    pub(crate) fn fire(&mut self, row: usize, ctx: &mut Ctx) -> Transition {
        if self.page.is_quirks() {
            self.scroll_quirks(row == 1);
            return Transition::Stay;
        }
        let Some(row) = self.page.rows().get(row).copied() else { return Transition::Stay };
        match row.setting {
            // Opt_ToggleFullScreen 0x00434B10: `g_screenId = 0` (0x29 in a battle) first, so
            // every branch leaves the panel; C283 takes the third, the mode switch, always.
            Setting::FullScreen => {
                toggle(Setting::FullScreen, ctx);
                Transition::Pop
            }
            Setting::OriginalBugs => Transition::Push(ScreenId::Options(Page::Quirks)),
            Setting::BattleView => Transition::Push(ScreenId::Options(Page::Battlefield)),
            // Opt_GameHelpContents 0x00434942: WinHelpA(hwnd, "l2help.hlp", HELP_CONTENTS, 1); ours is a screen [D] C241.
            Setting::StartGameHelp => Transition::Push(ScreenId::Help),
            other => {
                toggle(other, ctx);
                Transition::Stay
            }
        }
    }

    pub fn parent_hit() -> Rect {
        Rect::new(QUIRK_PARENT.0, QUIRK_PARENT.1, QUIRK_BOX, QUIRK_BOX)
    }

    pub fn quirk_hit(slot: usize) -> Rect {
        Rect::new(QUIRK_BOX_X, QUIRK_LIST_Y + slot as i32 * QUIRK_ROW_H, QUIRK_BOX, QUIRK_BOX)
    }

    /// #153: the bug under (x, y), as an index into [`quirk_rows`]; a heading is none.
    pub fn quirk_at(top: usize, x: i32, y: i32) -> Option<usize> {
        let items = quirk_items();
        let slot = (0..QUIRK_ROWS.min(items.len().saturating_sub(top)))
            .find(|s| OptionsScreen::quirk_hit(*s).contains(x, y))?;
        match items[top + slot] {
            QuirkItem::Bug(i) => Some(i),
            QuirkItem::Heading(_) => None,
        }
    }
}

impl Screen for OptionsScreen {
    fn id(&self) -> ScreenId {
        ScreenId::Options(self.page)
    }

    fn origin_y(&self) -> i32 {
        self.page.lift()
    }

    fn title(&self, ctx: &Ctx) -> String {
        match (self.page.group(), self.page.screen_id()) {
            (Some(g), Some(id)) => format!("{} — screen 0x{id:02X}", ctx.assets.shell.text(g, 0)),
            _ if self.page == Page::Battlefield => BATTLEFIELD_HEADING.to_string(),
            _ => "The original game's bugs".to_string(),
        }
    }

    /// #81, C296 `[D]`: x 48..432, centred on the original's map area, so on the
    /// widened one. At 640 `Centred` and `Inherit` are the same origin.
    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Centred
    }

    fn take_clicks(&mut self) -> u8 {
        self.press.take_clicks()
    }

    fn take_redraw(&mut self) -> bool {
        self.press.take_redraw()
    }

    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        for row in self.press.tick(&mut ctx.game.pulses) {
            let t = self.fire(row, ctx);
            if t != Transition::Stay {
                return t;
            }
        }
        Transition::Stay
    }

    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        match event {
            // `Screen_FrameInput` (`0x0042FF10`) tests `g_mouseRightReleased`
            // first on all four of these ids, and `L2.eng` group 12 index 0
            // says it in English: *"Click Right to Exit"*.
            //
            // arm: 0x0042FF10/options-right-close right-release
            Event::RightClick { .. } => Transition::Pop,

            Event::Pointer { x, y } => {
                self.press.event(&self.widgets(), event);
                if self.page.is_quirks() {
                    self.hover = OptionsScreen::quirk_at(self.top, x, y);
                    self.hover_parent = OptionsScreen::parent_hit().contains(x, y);
                } else {
                    self.hover = None;
                    self.hover_parent = false;
                }
                Transition::Stay
            }
            Event::PointerLeft => {
                self.press.event(&self.widgets(), event);
                Transition::Stay
            }

            // **`Ui_OkButtonClicked` (`0x0040E7E4`), on the RELEASE**, which is
            // the second test of all four arms: `if (g_mouseLeftReleased == 0)
            // return 0;` and then the 24 × 24 box. Ours closed on the press.
            //
            // The quirks page is ours and closes the same way, so that one
            // corner picture
            // arm: 0x0040E7E4/options-ok left-release
            Event::Release { x, y } => {
                self.press.event(&self.widgets(), event);
                if self.page.close_hit().contains(x, y) {
                    return Transition::Pop;
                }
                Transition::Stay
            }

            Event::Click { .. } | Event::DoubleClick { .. } if !self.page.is_quirks() => {
                let fired = self.press.event(&self.widgets(), event);
                debug_assert!(fired.is_none(), "every options row is kind 5");
                Transition::Stay
            }

            // arm: ours/options-quirks-page left-press
            Event::Click { .. } | Event::DoubleClick { .. } => {
                if let Some(i) = self.press.event(&self.widgets(), event) {
                    return self.fire(i, ctx);
                }
                let Event::Click { x, y } = event else { return Transition::Stay };
                if OptionsScreen::parent_hit().contains(x, y) {
                    let reproduced = quirk_group(ctx.game) == l2_net::Group::AllFixed;
                    set_all_quirks(reproduced, ctx.game);
                    return Transition::Stay;
                }
                let rows = quirk_rows();
                if let Some(i) = OptionsScreen::quirk_at(self.top, x, y) {
                    let now = quirk_reproduced(rows[i], ctx.game);
                    set_quirk(rows[i], !now, ctx.game);
                }
                Transition::Stay
            }

            _ => Transition::Stay,
        }
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let a = &ctx.assets.shell;
        let pen = Pen {
            assets: a,
            ink: &ctx.assets.ink,
            chrome: ctx.assets.chrome.as_ref(),
            shadow: Some(font::SHADOW),
            caps: None,
        };

        let (bx, by, cols, rows, set) = self.page.window();
        pen.window(canvas, bx, by, cols, rows, set);

        if self.page.is_quirks() {
            self.draw_quirks(ctx, canvas, &pen);
        } else {
            self.draw_panel(ctx, canvas, &pen);
        }
        let _ = (bx, by, cols, rows);

        // Screen_DisplayOptions 0x004152EA: Ui_OkButton(0x188,0x100,0).
        let (cx, cy) = self.page.close_at();
        pen.ok_button(canvas, cx, cy, 0);
    }
}

impl OptionsScreen {
    pub(super) fn draw_panel(&self, ctx: &Ctx, canvas: &mut Canvas, pen: &Pen) {
        let a = &ctx.assets.shell;
        // [D] C307: the fold has no group; its rows are all `Label::Ours`.
        let group = self.page.group().unwrap_or(GROUP_DISPLAY);
        let (hx, hy) = self.page.heading_at();
        let heading = match self.page.group() {
            Some(g) => a.text(g, 0).to_string(),
            None => BATTLEFIELD_HEADING.to_string(),
        };
        pen.heading(canvas, hx, hy, &heading, font::TEXT);

        for (i, row) in self.page.rows().iter().enumerate() {
            let label = match row.label {
                Label::Eng(n) => a.text(group, n).to_string(),
                Label::Ours(s) => s.to_string(),
            };
            pen.body(canvas, row.label_at.0, row.label_at.1, &label, font::TEXT);

            if matches!(row.setting, Setting::OriginalBugs) {
                let word = quirk_fixes_word(ctx.game, true);
                pen.body(canvas, row.state_x, row.label_at.1, &word, font::TEXT);
            } else if !row.is_button() {
                let word = state_word(row, ctx);
                pen.body(canvas, row.state_x, row.label_at.1, &word, font::TEXT);
            }

            // `Widget_Draw`: the record's frame, plus one while `+0x0D` runs.
            let (wx, wy) = row.widget_at;
            let frame = WIDGET_FRAME + usize::from(self.press.is_pressed(i));
            if !pen.system_frame(canvas, frame, wx, wy) {
                shell::button_recess(canvas, wx, wy, WIDGET, WIDGET);
            }
        }

        if let Some(y) = self.page.divider_y() {
            let x0 = self.page.rows().first().map_or(0x60, |r| r.label_at.0);
            draw_divider(canvas, pen, OURS_CAPTION, (x0, self.page.close_at().0 + WIDGET), y);
        }

        // Screen_DisplayOptions 0x004152EA: `if (!fullScreen)` the F5 note, colour 0x3f (00410000.c:1947).
        if self.page == Page::Display && !ctx.game.prefs.full_screen {
            let note = a.text(group, DISPLAY_F5_NOTE).to_string();
            pen.body(
                canvas,
                DISPLAY_F5_NOTE_AT.0,
                DISPLAY_F5_NOTE_AT.1,
                &note,
                font::TEXT,
            );
        }
    }

    fn draw_quirks(&self, ctx: &Ctx, canvas: &mut Canvas, pen: &Pen) {
        let ink = &ctx.assets.ink;
        let (hx, hy) = self.page.heading_at();
        pen.heading(canvas, hx, hy, "The original game's bugs", font::TEXT);

        pen.body(canvas, QUIRK_NOTE_AT.0, QUIRK_NOTE_AT.1, quirk_note(ctx.game), font::TEXT);
        check_box(canvas, QUIRK_PARENT.0, QUIRK_PARENT.1, quirk_parent_tick(ctx.game), self.hover_parent);
        let parent = format!("Bugs fixed: {}", quirk_fixes_word(ctx.game, false));
        pen.body(canvas, QUIRK_PARENT.0 + 20, QUIRK_PARENT.1 - 2, &parent, font::TEXT);
        let span = self.quirk_span();
        pen.body(canvas, QUIRK_TEXT_RIGHT - pen.body_width(&span), QUIRK_PARENT.1 - 2, &span, font::TEXT);

        let room = QUIRK_TEXT_RIGHT - QUIRK_LIST_X;
        let rows = quirk_rows();
        for (slot, item) in quirk_items().into_iter().skip(self.top).take(QUIRK_ROWS).enumerate() {
            let y = QUIRK_LIST_Y + slot as i32 * QUIRK_ROW_H;
            let i = match item {
                QuirkItem::Bug(i) => i,
                QuirkItem::Heading(section) => {
                    draw_divider(canvas, pen, section.heading(), (QUIRK_BOX_X, QUIRK_TEXT_RIGHT), y - 2);
                    continue;
                }
            };
            let row = &rows[i];
            let ticked = quirk_ticked(*row, ctx.game);
            // [D] #300: a box that does not answer a click does not light under the pointer.
            let lit = self.hover == Some(i) && !quirk_locked(*row, ctx.game);
            check_box(canvas, QUIRK_BOX_X, y, u8::from(ticked), lit);
            let lock = if quirk_fixed_online(*row, ctx.game) { QUIRK_LOCK } else { "" };
            let line = quirk_line(row.entry, quirk_summary(*row), lock, room, |s| pen.body_width(s));
            pen.body(canvas, QUIRK_LIST_X, y - 2, &line, font::TEXT);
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

/// [D] C290: the caption centred between `x0` and `x1`, a rule either side; #153's group headings too.
fn draw_divider(canvas: &mut Canvas, pen: &Pen, caption: &str, (x0, x1): (i32, i32), y: i32) {
    let w = pen.body_width(caption);
    let tx = x0 + (x1 - x0 - w) / 2;
    pen.body(canvas, tx, y, caption, font::TEXT);
    let (gap, ry) = (8, y + DIVIDER_RULE_DY);
    canvas.fill_rect(x0, ry, tx - gap - x0, 1, font::TEXT);
    canvas.fill_rect(tx + w + gap, ry, x1 - (tx + w + gap), 1, font::TEXT);
}

/// [D] C290: the rule's height under the caption's top, the body font's middle.
const DIVIDER_RULE_DY: i32 = 8;

fn check_box(canvas: &mut Canvas, x: i32, y: i32, state: u8, hover: bool) {
    // [D] C283: an outline, dark when ticked, as a check box reads on the parchment.
    let edge = if hover { font::HIGHLIGHT } else { font::TEXT };
    let n = QUIRK_BOX;
    for (rx, ry, w, h) in [(x, y, n, 1), (x, y + n - 1, n, 1), (x, y, 1, n), (x + n - 1, y, 1, n)] {
        canvas.fill_rect(rx, ry, w, h, edge);
    }
    match state {
        1 => canvas.fill_rect(x + 3, y + 3, n - 6, n - 6, font::TEXT),
        2 => canvas.fill_rect(x + 3, y + n / 2 - 1, n - 6, 2, font::TEXT),
        _ => {}
    }
}
