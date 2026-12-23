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

pub struct OptionsScreen {
    pub(super) page: Page,
    /// #276: the bug pointed at, or reached with Up and Down.
    pub(super) hover: Option<usize>,
    pub(super) hover_parent: bool,
    /// [D] #303: the explanation box is up; frames the pointer has been on `hover` without one.
    pub(super) tip: bool,
    pub(super) rest: u32,
    pub(super) redraw: bool,
    /// [D] #303: the highlight last moved down the list, so the rows ahead are below it.
    pub(super) down: bool,
    pub(super) top: usize,
    /// #276: [`quirk_fine`], read off the window at each event and each draw.
    pub(super) fine: bool,
    /// **`Widget_Test`'s per-record state for the page's table** — the press
    /// timer at `+0x0D` that holds the pressed frame up and fires the handler
    /// when it runs out. See [`Row::kind`].
    pub(super) press: Press,
}

impl OptionsScreen {
    pub fn new(page: Page) -> OptionsScreen {
        OptionsScreen { page, hover: None, hover_parent: false, tip: false, rest: 0, redraw: false, down: false, top: 0, fine: false, press: Press::new() }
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
        std::mem::take(&mut self.redraw) | self.press.take_redraw()
    }

    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        self.rest_quirk();
        for row in self.press.tick(&mut ctx.game.pulses) {
            let t = self.fire(row, ctx);
            if t != Transition::Stay {
                return t;
            }
        }
        Transition::Stay
    }

    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        self.fit_quirks(ctx.assets);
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
                    // [D] #276: a heading or a gap between rows keeps the last bug's explanation up.
                    match OptionsScreen::quirk_at(self.fine, self.top, x, y) {
                        None if OptionsScreen::quirk_list_area(self.fine).contains(x, y) => {}
                        at => self.point_quirk(at),
                    }
                    self.hover_parent = OptionsScreen::parent_hit(self.fine).contains(x, y);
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
                if OptionsScreen::parent_hit(self.fine).contains(x, y) {
                    let reproduced = quirk_group(ctx.game) == l2_net::Group::AllFixed;
                    set_all_quirks(reproduced, ctx.game);
                    return Transition::Stay;
                }
                if let Some(i) = OptionsScreen::quirk_at(self.fine, self.top, x, y) {
                    toggle_quirk(i, ctx.game);
                }
                Transition::Stay
            }

            // [D] #276; App_WndProc 0x004B29BE WM_KEYDOWN has no VK_UP or VK_DOWN case (004b0000.c:1903-2057) [V].
            // arm: ours/options-quirks-keys key
            Event::KeyDown(key) if self.page.is_quirks() => {
                match key {
                    Key::Up => self.step_quirk(false),
                    Key::Down => self.step_quirk(true),
                    Key::Space => {
                        if let Some(i) = self.hover {
                            toggle_quirk(i, ctx.game);
                        }
                    }
                    _ => {}
                }
                Transition::Stay
            }

            _ => Transition::Stay,
        }
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        self.fit_quirks(ctx.assets);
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
            } else if matches!(row.setting, Setting::BattleView) {
                // [D] #267: no such row in the original; word drawn as `Screen_DisplayOptions` 0x004152EA draws its state words.
                pen.body(canvas, row.state_x, row.label_at.1, &battle_view_word(ctx), font::TEXT);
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
}

/// [D] C290: the caption centred between `x0` and `x1`, a rule either side.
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
