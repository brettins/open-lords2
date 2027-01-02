//! C315, `[D]` ours, #133: the Classic or Enhanced box. No `g_screenId`, no painter and no
//! `L2.eng` group: `App_WinMain` (`0x0040E9AB`) asks nothing between `Options_Load` and the intro.

use l2_view::fine::Ratio;
use l2_view::{dim, Canvas};

use crate::game::Experience;
use crate::input::{Event, Key, Rect};
use crate::movie::Film;
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::lobby::draw::{button, pens_over, storybook, Look};
use crate::screens::setup::SetupPage;
use crate::shell::{self, font, RIM};

pub const HEADING: &str = "Classic or Enhanced";
pub const LATER: &str = "You can change this later in the Options menu.";

/// `Ui_DrawBox` (`0x00409397`) cells: x 32..608, y 48..432.
pub const BOX: (i32, i32, i32, i32) = (0x20, 0x30, 0x24, 0x18);
/// [D] C477: the gap inside the rim, between title, cards and last line, and inside a card.
const GAP: i32 = 16;
const HEADING_Y: i32 = BOX.1 + RIM + GAP;
const CARD_W: i32 = 248;
const CARD_Y: i32 = HEADING_Y + 20 + GAP;
const CARD_X: [i32; 2] = [BOX.0 + RIM + GAP, BOX.0 + RIM + GAP * 2 + CARD_W];
const PICTURE_DY: i32 = GAP;
const NAME_DY: i32 = PICTURE_DY + preview::H + 12;
const LINES_DY: i32 = NAME_DY + 20 + 12;
const LINE_STEP: i32 = 16;
const CARD_H: i32 = LINES_DY + LINE_STEP + 12 + GAP;
/// C414, `[D]`: `Fntl2_9.pl8` (`g_fontSmall` `0x005C9A90`) for all but the title and the names.
const PLAIN: shell::Face = shell::Face::Small;
const MORE: &str = "More info";
const MORE_W: i32 = 96;
const MORE_Y: i32 = CARD_Y + CARD_H + 12;
const FOOT_Y: i32 = MORE_Y + 24 + 12;
pub const MORE_BUTTON: Rect = Rect::new(320 - MORE_W / 2, MORE_Y, MORE_W, 24);

pub fn card(e: Experience) -> Rect {
    Rect::new(CARD_X[e as usize], CARD_Y, CARD_W, CARD_H)
}

pub struct ExperienceScreen {
    /// C315: the lit card; it starts on Enhanced, which Enter takes.
    selected: Experience,
    /// C477: *More info* is open.
    info: Option<Info>,
    redraw: bool,
    /// `Widget_Test` (`0x0040DA1E`) `Sound_RestartSlot(1)`: one per card pressed.
    clicks: u8,
    /// C414: made at the first draw, and again at another [`Ratio`] (#639).
    pictures: Option<(Ratio, [Option<Picture>; 2])>,
}

impl ExperienceScreen {
    pub fn new() -> ExperienceScreen {
        ExperienceScreen { selected: Experience::Enhanced, info: None, redraw: true, clicks: 0, pictures: None }
    }

    pub fn selected(&self) -> Experience {
        self.selected
    }

    pub fn info(&self) -> Option<&Info> {
        self.info.as_ref()
    }

    fn page(&self) -> SetupPage {
        if self.info.is_some() { info::PAGE } else { SetupPage::Title }
    }

    fn close_info(&mut self) {
        if let Some(mut info) = self.info.take() {
            self.clicks += info.take_clicks();
        }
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
        Some(self.page().palette())
    }

    fn take_clicks(&mut self) -> u8 {
        core::mem::take(&mut self.clicks) + self.info.as_mut().map_or(0, Info::take_clicks)
    }

    fn take_redraw(&mut self) -> bool {
        core::mem::take(&mut self.redraw)
    }

    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        if let Some(info) = &mut self.info {
            self.redraw |= info.tick(&mut ctx.game.pulses);
        }
        Transition::Stay
    }

    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        self.redraw = true;
        if let Some(info) = &mut self.info {
            info.fit(ctx);
            if info.handle(event) {
                self.close_info();
            }
            return Transition::Stay;
        }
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
            // arm: ours/more-info-open left-press
            Event::Click { x, y } if MORE_BUTTON.contains(x, y) => {
                self.clicks += 1;
                self.info = Some(Info::new(ctx));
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
        let (x, y, cols, rows) = BOX;
        if !shell::background(canvas, &ctx.assets.shell, SetupPage::Title.background()) {
            canvas.clear(ctx.assets.ink.background);
        }
        let palette = palette_of(ctx, SetupPage::Title);
        if let Some(info) = &mut self.info {
            info.fit(ctx);
            canvas.remap(&dim::between(palette, palette_of(ctx, info::PAGE), dim::LEFT));
            return info.draw(ctx, canvas);
        }
        let pens = pens_over(ctx, font::SHADOW_GATEWAY);
        let pen = &pens.body;
        // `Sprite_GenBox` (`0x00409346`) over `panels2`, the setup pages' window.
        pen.window_from(canvas, shell::WINDOW_SHEET, x, y, cols, rows);
        storybook(canvas, &pens, x, HEADING_Y, cols * 16, HEADING, font::TEXT);

        let ratio = Ratio::zoomed(ctx.assets.window_scale);
        if self.pictures.as_ref().is_none_or(|(r, _)| *r != ratio) {
            self.pictures = Some((ratio, Experience::ALL.map(|e| Picture::of(e, ctx, ratio, palette))));
        }
        let pictures = self.pictures.as_ref().map(|(_, p)| p);
        for e in Experience::ALL {
            let r = card(e);
            // `Gfx_DrawBevel` (`0x00403EE4`), the setup pages' menu item.
            shell::button_recess(canvas, r.x, r.y, r.w, r.h);
            if self.selected == e {
                press_in(canvas, r, palette);
            }
            if let Some(p) = pictures.and_then(|p| p[e as usize].as_ref()) {
                p.draw(canvas, r.x + (r.w - preview::width(e)) / 2, r.y + PICTURE_DY);
            }
            storybook(canvas, &pens, r.x, r.y + NAME_DY, r.w, e.name(), font::TEXT);
            for (i, line) in e.lines().iter().enumerate() {
                pen.text_in(PLAIN, canvas, r.x + (r.w - pen.width_in(PLAIN, line)) / 2, r.y + LINES_DY + LINE_STEP * i as i32, line, font::TEXT);
            }
        }
        button(canvas, pen, MORE_BUTTON, MORE, Look::Plain);

        pen.text_in(PLAIN, canvas, x + (cols * 16 - pen.width_in(PLAIN, LATER)) / 2, FOOT_Y, LATER, font::TEXT);
    }
}

fn palette_of<'a>(ctx: &'a Ctx, page: SetupPage) -> &'a l2_formats::Palette {
    ctx.assets.shell.palette(page.palette()).unwrap_or(&ctx.assets.palette)
}

/// [D] C477: the lit card: its ground darker, a shadow inside its top and left, its bottom and right edge left light.
fn press_in(canvas: &mut Canvas, r: Rect, palette: &l2_formats::Palette) {
    let (ground, edge) = (dim::between(palette, palette, 80), dim::between(palette, palette, 45));
    canvas.remap_rect(&edge, r.x, r.y, r.w, 3);
    canvas.remap_rect(&edge, r.x, r.y + 3, 3, r.h - 3);
    canvas.remap_rect(&ground, r.x + 3, r.y + 3, r.w - 5, r.h - 5);
}

#[path = "experience_info.rs"]
pub mod info;
use info::Info;

#[path = "experience_preview.rs"]
mod preview;
use preview::Picture;

#[cfg(test)]
#[path = "experience_tests.rs"]
mod tests;
