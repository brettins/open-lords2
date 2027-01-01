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
pub const IN_USE: &str = "In use";
pub const CUSTOM: &str = "Your settings match neither. A card sets everything it lists.";
pub const LATER: &str = "Change it later: Options, Classic or Enhanced.";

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
/// C414: the outline of the card in use, and of the lit one ahead of the intro.
const OUTLINE: i32 = 3;
const LINE_STEP: i32 = 16;
/// C414, `[D]`: `Fntl2_9.pl8` (`g_fontSmall` `0x005C9A90`) for all but the title and the names, on their baseline.
const PLAIN: shell::Face = shell::Face::Small;
const PLAIN_DROP: i32 = font::sharp::BASE_ROW - font::sharp::SMALL_BASE_ROW;
const FOOT_Y: i32 = 388;
pub const OK: Rect = Rect::new(CARD_X[1] + CARD_W - 24, FOOT_Y, 24, 24);

pub fn card(e: Experience) -> Rect {
    Rect::new(CARD_X[e as usize], CARD_Y, CARD_W, CARD_H)
}

pub struct ExperienceScreen {
    /// C315: `true` ahead of the intro; a pick then goes on to it.
    first: bool,
    /// C315: the lit card; ahead of the intro it starts on Enhanced, which Enter takes.
    selected: Option<Experience>,
    redraw: bool,
    /// `Widget_Test` (`0x0040DA1E`) `Sound_RestartSlot(1)`: one per card pressed.
    clicks: u8,
    /// C414: made at the first draw, and again at another [`Ratio`] (#639).
    pictures: Option<(Ratio, [Option<Picture>; 2])>,
}

impl ExperienceScreen {
    pub fn new(first: bool) -> ExperienceScreen {
        ExperienceScreen { first, selected: first.then_some(Experience::Enhanced), redraw: true, clicks: 0, pictures: None }
    }

    pub fn selected(&self) -> Option<Experience> {
        self.selected
    }

    fn pick(&mut self, e: Experience, ctx: &mut Ctx) -> Transition {
        e.apply(&mut ctx.game.prefs);
        crate::screens::options::quirks_follow_prefs(ctx.game);
        self.selected = Some(e);
        self.leave(ctx)
    }

    fn leave(&mut self, ctx: &mut Ctx) -> Transition {
        if !self.first {
            return Transition::Stay;
        }
        ctx.game.prefs.experience_asked = true;
        // `App_WinMain` (`0x0040E9AB`) `Film_PlayOrSkip(0)` (`0x004B3571`): the intro.
        Transition::Replace(ScreenId::Movie(Film::Intro))
    }
}

impl Screen for ExperienceScreen {
    fn id(&self) -> ScreenId {
        ScreenId::Experience(self.first)
    }

    fn title(&self, _ctx: &Ctx) -> String {
        HEADING.into()
    }

    fn frame(&self) -> crate::screen::Frame {
        match self.first {
            true => crate::screen::Frame::Page,
            // C464: its middle where the options boxes have theirs.
            false => crate::screen::Frame::OnMap(BOX.0 + BOX.2 * 8),
        }
    }

    fn palette(&self) -> Option<&'static str> {
        self.first.then(|| SetupPage::Title.palette())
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
            // `App_WndProc` 0x004B29BE `case 0x1b`: in a game Escape is `Machine::handle_event`'s.
            // C315: ahead of the intro Escape takes the lit card.
            Event::KeyDown(Key::Escape) if self.first => self.pick(self.selected.unwrap_or(Experience::Enhanced), ctx),
            Event::RightClick { .. } => match self.first {
                true => self.pick(self.selected.unwrap_or(Experience::Enhanced), ctx),
                false => Transition::Pop,
            },
            Event::KeyDown(Key::Left) => {
                self.selected = Some(Experience::Classic);
                Transition::Stay
            }
            Event::KeyDown(Key::Right) => {
                self.selected = Some(Experience::Enhanced);
                Transition::Stay
            }
            Event::KeyDown(Key::Enter) => match self.selected {
                Some(e) => self.pick(e, ctx),
                None => Transition::Stay,
            },
            Event::Pointer { x, y } => {
                let at = Experience::ALL.into_iter().find(|e| card(*e).contains(x, y));
                if at.is_some() || !self.first {
                    self.selected = at;
                }
                Transition::Stay
            }
            // `Ui_OkButtonClicked` 0x0040E7E4: left release inside the 0x18 square, no sound. [I]
            Event::Release { x, y } if !self.first && OK.contains(x, y) => Transition::Pop,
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
        let pens = pens_over(ctx, if self.first { font::SHADOW_GATEWAY } else { font::SHADOW });
        let pen = &pens.body;
        let (x, y, cols, rows) = BOX;
        if self.first {
            if !shell::background(canvas, &ctx.assets.shell, SetupPage::Title.background()) {
                canvas.clear(ctx.assets.ink.background);
            }
            // `Sprite_GenBox` (`0x00409346`) over `panels2`, the setup pages' window.
            pen.window_from(canvas, shell::WINDOW_SHEET, x, y, cols, rows);
        } else {
            pen.window(canvas, x, y, cols, rows, shell::BOX_SET);
        }
        storybook(canvas, &pens, x, HEADING_Y, cols * 16, HEADING, font::TEXT);

        let in_use = Experience::of(&ctx.game.prefs);
        let outlined = if self.first { self.selected } else { in_use };
        let ratio = Ratio::zoomed(ctx.assets.window_scale);
        if self.pictures.as_ref().is_none_or(|(r, _)| *r != ratio) {
            let palette = palette_under(ctx, self.first);
            self.pictures = Some((ratio, Experience::ALL.map(|e| Picture::of(e, ctx, ratio, palette))));
        }
        let pictures = self.pictures.as_ref().map(|(_, p)| p);
        for e in Experience::ALL {
            let r = card(e);
            match self.first {
                // `Gfx_DrawBevel` (`0x00403EE4`), the setup pages' menu item.
                true => shell::button_recess(canvas, r.x, r.y, r.w, r.h),
                false => pen.inset(canvas, r),
            }
            let border = match (outlined == Some(e), self.selected == Some(e)) {
                (true, _) => OUTLINE,
                (false, lit) => i32::from(lit),
            };
            for k in 0..border {
                pen.outline(canvas, r.x + k, r.y + k, r.w - 2 * k, r.h - 2 * k, font::TEXT);
            }
            if let Some(p) = pictures.and_then(|p| p[e as usize].as_ref()) {
                p.draw(canvas, r.x + PAD, r.y + PICTURE_DY);
            }
            storybook(canvas, &pens, r.x + PAD, r.y + NAME_DY, 0, e.name(), font::TEXT);
            if !self.first && in_use == Some(e) {
                let w = pen.width_in(PLAIN, IN_USE);
                pen.text_in(PLAIN, canvas, r.x + r.w - PAD - w, r.y + NAME_DY + PLAIN_DROP, IN_USE, font::TEXT);
            }
            for (i, line) in e.lines().iter().enumerate() {
                pen.text_in(PLAIN, canvas, r.x + PAD, r.y + LINES_DY + LINE_STEP * i as i32, line, font::TEXT);
            }
        }

        if self.first {
            pen.text_in(PLAIN, canvas, x + (cols * 16 - pen.width_in(PLAIN, LATER)) / 2, FOOT_Y, LATER, font::TEXT);
        } else {
            if in_use.is_none() {
                pen.text_in(PLAIN, canvas, CARD_X[0], FOOT_Y, CUSTOM, font::TEXT);
            }
            pen.ok_button(canvas, OK.x, OK.y, 0);
        }
    }
}

/// C178: `Machine::palette_name`'s answer for this screen, which a `Ctx` does not carry.
fn palette_under<'a>(ctx: &'a Ctx, first: bool) -> &'a l2_formats::Palette {
    let name = match &ctx.game.battle {
        _ if first => Some(SetupPage::Title.palette()),
        Some(b) => Some(b.ground().palette()),
        None => None,
    };
    name.and_then(|n| ctx.assets.shell.palette(n)).unwrap_or(&ctx.assets.palette)
}

#[path = "experience_preview.rs"]
mod preview;
use preview::Picture;

#[cfg(test)]
#[path = "experience_tests.rs"]
mod tests;
