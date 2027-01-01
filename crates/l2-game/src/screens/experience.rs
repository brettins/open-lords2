//! C315, `[D]` ours, #133: the Classic or Enhanced box. No `g_screenId`, no painter and no
//! `L2.eng` group: `App_WinMain` (`0x0040E9AB`) asks nothing between `Options_Load` and the intro.

use l2_view::fine::Ratio;
use l2_view::Canvas;

use crate::game::Experience;
use crate::input::{Event, Key, Rect};
use crate::movie::Film;
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::lobby::draw::{pens_over, storybook};
use crate::screens::setup::SetupPage;
use crate::shell::{self, font};

pub const HEADING: &str = "Classic or Enhanced";
pub const LATER: &str = "You can change this later in the Options menu.";

/// `Ui_DrawBox` (`0x00409397`) cells: x 32..608, y 48..432.
pub const BOX: (i32, i32, i32, i32) = (0x20, 0x30, 0x24, 0x18);
const HEADING_Y: i32 = 0x40;
const CARD_W: i32 = 248;
const CARD_H: i32 = 270;
const CARD_Y: i32 = 100;
const CARD_X: [i32; 2] = [56, 336];
const PAD: i32 = (CARD_W - preview::width(Experience::Enhanced)) / 2;
const PICTURE_DY: i32 = 14;
const NAME_DY: i32 = 140;
const LINES_DY: i32 = 166;
/// C414: the outline of the lit card.
const OUTLINE: i32 = 3;
const LINE_STEP: i32 = 16;
/// C414, `[D]`: `Fntl2_9.pl8` (`g_fontSmall` `0x005C9A90`) for all but the title and the names, on their baseline.
const PLAIN: shell::Face = shell::Face::Small;
const FOOT_Y: i32 = 388;

pub fn card(e: Experience) -> Rect {
    Rect::new(CARD_X[e as usize], CARD_Y, CARD_W, CARD_H)
}

pub struct ExperienceScreen {
    /// C315: the lit card; it starts on Enhanced, which Enter takes.
    selected: Experience,
    redraw: bool,
    /// `Widget_Test` (`0x0040DA1E`) `Sound_RestartSlot(1)`: one per card pressed.
    clicks: u8,
    /// C414: made at the first draw, and again at another [`Ratio`] (#639).
    pictures: Option<(Ratio, [Option<Picture>; 2])>,
}

impl ExperienceScreen {
    pub fn new() -> ExperienceScreen {
        ExperienceScreen { selected: Experience::Enhanced, redraw: true, clicks: 0, pictures: None }
    }

    pub fn selected(&self) -> Experience {
        self.selected
    }

    fn pick(&mut self, e: Experience, ctx: &mut Ctx) -> Transition {
        e.apply(&mut ctx.game.prefs);
        crate::screens::options::quirks_follow_prefs(ctx.game);
        ctx.game.prefs.experience_asked = true;
        // `App_WinMain` (`0x0040E9AB`) `Film_PlayOrSkip(0)` (`0x004B3571`): the intro.
        Transition::Replace(ScreenId::Movie(Film::Intro))
    }
}

impl Screen for ExperienceScreen {
    fn id(&self) -> ScreenId {
        ScreenId::Experience
    }

    fn title(&self, _ctx: &Ctx) -> String {
        HEADING.into()
    }

    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Page
    }

    fn palette(&self) -> Option<&'static str> {
        Some(SetupPage::Title.palette())
    }

    fn take_clicks(&mut self) -> u8 {
        core::mem::take(&mut self.clicks)
    }

    fn take_redraw(&mut self) -> bool {
        core::mem::take(&mut self.redraw)
    }

    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        self.redraw = true;
        match event {
            // C315: `App_WndProc` 0x004B29BE `case 0x1b` quits; ahead of the intro Escape takes the lit card.
            Event::KeyDown(Key::Escape | Key::Enter) | Event::RightClick { .. } => self.pick(self.selected, ctx),
            Event::KeyDown(Key::Left) => {
                self.selected = Experience::Classic;
                Transition::Stay
            }
            Event::KeyDown(Key::Right) => {
                self.selected = Experience::Enhanced;
                Transition::Stay
            }
            Event::Pointer { x, y } => {
                if let Some(at) = Experience::ALL.into_iter().find(|e| card(*e).contains(x, y)) {
                    self.selected = at;
                }
                Transition::Stay
            }
            Event::Click { x, y } => match Experience::ALL.into_iter().find(|e| card(*e).contains(x, y)) {
                Some(e) => {
                    self.clicks += 1;
                    self.pick(e, ctx)
                }
                None => Transition::Stay,
            },
            _ => Transition::Stay,
        }
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let pens = pens_over(ctx, font::SHADOW_GATEWAY);
        let pen = &pens.body;
        let (x, y, cols, rows) = BOX;
        if !shell::background(canvas, &ctx.assets.shell, SetupPage::Title.background()) {
            canvas.clear(ctx.assets.ink.background);
        }
        // `Sprite_GenBox` (`0x00409346`) over `panels2`, the setup pages' window.
        pen.window_from(canvas, shell::WINDOW_SHEET, x, y, cols, rows);
        storybook(canvas, &pens, x, HEADING_Y, cols * 16, HEADING, font::TEXT);

        let ratio = Ratio::zoomed(ctx.assets.window_scale);
        if self.pictures.as_ref().is_none_or(|(r, _)| *r != ratio) {
            let palette = ctx.assets.shell.palette(SetupPage::Title.palette()).unwrap_or(&ctx.assets.palette);
            self.pictures = Some((ratio, Experience::ALL.map(|e| Picture::of(e, ctx, ratio, palette))));
        }
        let pictures = self.pictures.as_ref().map(|(_, p)| p);
        for e in Experience::ALL {
            let r = card(e);
            // `Gfx_DrawBevel` (`0x00403EE4`), the setup pages' menu item.
            shell::button_recess(canvas, r.x, r.y, r.w, r.h);
            let border = if self.selected == e { OUTLINE } else { 0 };
            for k in 0..border {
                pen.outline(canvas, r.x + k, r.y + k, r.w - 2 * k, r.h - 2 * k, font::TEXT);
            }
            if let Some(p) = pictures.and_then(|p| p[e as usize].as_ref()) {
                p.draw(canvas, r.x + PAD, r.y + PICTURE_DY);
            }
            storybook(canvas, &pens, r.x + PAD, r.y + NAME_DY, 0, e.name(), font::TEXT);
            for (i, line) in e.lines().iter().enumerate() {
                pen.text_in(PLAIN, canvas, r.x + PAD, r.y + LINES_DY + LINE_STEP * i as i32, line, font::TEXT);
            }
        }

        pen.text_in(PLAIN, canvas, x + (cols * 16 - pen.width_in(PLAIN, LATER)) / 2, FOOT_Y, LATER, font::TEXT);
    }
}

#[path = "experience_preview.rs"]
mod preview;
use preview::Picture;

#[cfg(test)]
#[path = "experience_tests.rs"]
mod tests;
