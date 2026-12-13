//! C315, `[D]` ours, #133: the Classic or Enhanced box. No `g_screenId`, no painter and no
//! `L2.eng` group: the original asks nothing like it. Asked once before the intro, and
//! opened again from the Options drop-down.

use l2_view::Canvas;

use crate::game::Experience;
use crate::input::{Event, Key, Rect};
use crate::movie::Film;
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::conquest::WINDOW_SHEET;
use crate::screens::lobby::draw::{storybook, Pens};
use crate::screens::setup::SetupPage;
use crate::shell::{self, font, Pen};

pub const HEADING: &str = "Classic or Enhanced";
pub const IN_USE: &str = "In use";
pub const CUSTOM: &str = "Your settings match neither.";
pub const LATER: &str = "Change it later in the Options menu.";

/// `Ui_DrawBox` cells: x 32..608, y 64..416.
pub const BOX: (i32, i32, i32, i32) = (0x20, 0x40, 0x24, 0x16);
const HEADING_Y: i32 = 0x50;
const CARD_W: i32 = 256;
const CARD_H: i32 = 236;
const CARD_Y: i32 = 116;
const CARD_X: [i32; 2] = [48, 336];
/// The picture: a 16:9 screen, and the part of it the choice draws on.
const SCREEN: (i32, i32) = (192, 108);
const PAD: i32 = (CARD_W - SCREEN.0) / 2;
const SCREEN_DY: i32 = 16;
const CLASSIC_W: i32 = SCREEN.1 * 4 / 3;
/// `Map_DrawFrame`'s right column is 160 of 640 columns: a quarter of the 4:3 picture.
const COLUMN_W: i32 = CLASSIC_W / 4;
const NAME_DY: i32 = 134;
const LINES_DY: i32 = 162;
const LINE_STEP: i32 = 17;
const FOOT_Y: i32 = 370;
pub const OK: Rect = Rect::new(568, 370, 24, 24);

/// Greys every palette of the install shares: 0x20 white to 0x3F black.
const DARK: u8 = 0x3F;
const FIELD: u8 = 0x2C;
const COLUMN: u8 = 0x35;

pub fn card(e: Experience) -> Rect {
    Rect::new(CARD_X[e as usize], CARD_Y, CARD_W, CARD_H)
}

pub struct ExperienceScreen {
    /// Before the intro: a pick moves on, and there is nothing to go back to.
    first: bool,
    /// The card the pointer or the keys are on. Before the intro it starts on Enhanced, which Enter takes.
    selected: Option<Experience>,
    redraw: bool,
}

impl ExperienceScreen {
    pub fn new(first: bool) -> ExperienceScreen {
        ExperienceScreen { first, selected: first.then_some(Experience::Enhanced), redraw: true }
    }

    pub fn selected(&self) -> Option<Experience> {
        self.selected
    }

    fn pick(&mut self, e: Experience, ctx: &mut Ctx) -> Transition {
        e.apply(&mut ctx.game.prefs);
        self.selected = Some(e);
        self.leave(ctx)
    }

    fn leave(&mut self, ctx: &mut Ctx) -> Transition {
        if !self.first {
            return Transition::Stay;
        }
        ctx.game.prefs.experience_asked = true;
        // `App_WinMain`'s `FUN_004B3571(0)`: the intro this question was asked ahead of.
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

    /// Before the intro it is a page of its own in the title page's stone; in a game, a box over the map.
    fn frame(&self) -> crate::screen::Frame {
        match self.first {
            true => crate::screen::Frame::Page,
            false => crate::screen::Frame::Centred,
        }
    }

    fn palette(&self) -> Option<&'static str> {
        self.first.then(|| SetupPage::Title.palette())
    }

    fn take_redraw(&mut self) -> bool {
        core::mem::take(&mut self.redraw)
    }

    fn handle(&mut self, event: Event, ctx: &mut Ctx) -> Transition {
        self.redraw = true;
        match event {
            Event::KeyDown(Key::Escape) | Event::RightClick { .. } => match self.first {
                true => self.leave(ctx),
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
            Event::Release { x, y } if !self.first && OK.contains(x, y) => Transition::Pop,
            Event::Click { x, y } => match Experience::ALL.into_iter().find(|e| card(*e).contains(x, y)) {
                Some(e) => self.pick(e, ctx),
                None => Transition::Stay,
            },
            _ => Transition::Stay,
        }
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let head = Pen {
            assets: &ctx.assets.shell,
            ink: &ctx.assets.ink,
            chrome: ctx.assets.chrome.as_ref(),
            shadow: Some(if self.first { font::SHADOW_GATEWAY } else { font::SHADOW }),
            caps: Some(1),
        };
        let pens = Pens { head, body: head.flat() };
        let pen = &pens.body;
        let (x, y, cols, rows) = BOX;
        if self.first {
            if !shell::background(canvas, &ctx.assets.shell, SetupPage::Title.background()) {
                canvas.clear(ctx.assets.ink.background);
            }
            // `FUN_00409346(panels2, …)`, the setup pages' window.
            pen.window_from(canvas, WINDOW_SHEET, x, y, cols, rows);
        } else {
            pen.window(canvas, x, y, cols, rows, 1);
        }
        storybook(canvas, &pens, x, HEADING_Y, cols * 16, HEADING, font::TEXT);

        let in_use = Experience::of(&ctx.game.prefs);
        for e in Experience::ALL {
            let r = card(e);
            let chosen = self.selected == Some(e);
            match self.first {
                // `FUN_00403EE4`, the setup pages' menu item.
                true => shell::button_recess(canvas, r.x, r.y, r.w, r.h),
                false => pen.inset(canvas, r),
            }
            if chosen {
                pen.outline(canvas, r.x + 1, r.y + 1, r.w - 2, r.h - 2, font::HIGHLIGHT);
            }
            picture(canvas, e, r.x + PAD, r.y + SCREEN_DY);
            let ink = if chosen { font::HIGHLIGHT } else { font::TEXT };
            storybook(canvas, &pens, r.x + PAD, r.y + NAME_DY, 0, e.name(), ink);
            if !self.first && in_use == Some(e) {
                let w = pen.body_width(IN_USE);
                pen.body(canvas, r.x + r.w - PAD - w, r.y + NAME_DY + 8, IN_USE, font::TEXT);
            }
            for (i, line) in e.lines().iter().enumerate() {
                pen.body(canvas, r.x + PAD, r.y + LINES_DY + LINE_STEP * i as i32, line, font::TEXT);
            }
        }

        if self.first {
            pen.body_centred(canvas, x, FOOT_Y, cols * 16, LATER, font::TEXT);
        } else {
            if in_use.is_none() {
                pen.body(canvas, CARD_X[0], FOOT_Y, CUSTOM, font::TEXT);
            }
            pen.ok_button(canvas, OK.x, OK.y, 0);
        }
    }
}

/// A 16:9 screen: Classic lights the 4:3 middle, Enhanced all of it; the right column keeps its width.
fn picture(canvas: &mut Canvas, e: Experience, x: i32, y: i32) {
    let (w, h) = SCREEN;
    canvas.fill_rect(x, y, w, h, DARK);
    let lit = match e {
        Experience::Classic => CLASSIC_W,
        Experience::Enhanced => w,
    };
    let left = x + (w - lit) / 2;
    canvas.fill_rect(left + 1, y + 1, lit - COLUMN_W - 2, h - 2, FIELD);
    canvas.fill_rect(left + lit - COLUMN_W, y + 1, COLUMN_W - 1, h - 2, COLUMN);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Assets, Game, Prefs};
    use crate::screens::menubar::{row_rect, titles, DropdownScreen, MENUS};

    fn mid(e: Experience) -> (i32, i32) {
        let r = card(e);
        (r.x + r.w / 2, r.y + r.h / 2)
    }

    /// Ablation: `ctx.game.prefs.experience_asked = true` in `leave`, or `e.apply` in `pick`.
    #[test]
    fn before_the_intro_a_click_on_a_card_sets_it_and_goes_on_to_the_intro() {
        for e in Experience::ALL {
            let (mut game, assets) = (Game::new(1), Assets::placeholder());
            assert!(!game.prefs.experience_asked, "no prefs.ini was read");
            let mut ctx = Ctx { game: &mut game, assets: &assets };
            let (x, y) = mid(e);
            let t = ExperienceScreen::new(true).handle(Event::Click { x, y }, &mut ctx);
            assert_eq!(t, Transition::Replace(ScreenId::Movie(Film::Intro)));
            assert_eq!(Experience::of(&game.prefs), Some(e));
            assert!(game.prefs.experience_asked);
        }
    }

    /// Ablation: `first.then_some(Experience::Enhanced)` in `new`; the Escape arm's `self.leave`.
    #[test]
    fn enter_takes_enhanced_and_escape_goes_on_with_the_rows_as_they_were() {
        let (mut game, assets) = (Game::new(1), Assets::placeholder());
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        let t = ExperienceScreen::new(true).handle(Event::KeyDown(Key::Enter), &mut ctx);
        assert_eq!(t, Transition::Replace(ScreenId::Movie(Film::Intro)));
        assert_eq!(Experience::of(&game.prefs), Some(Experience::Enhanced));

        let mut game = Game::new(1);
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        let t = ExperienceScreen::new(true).handle(Event::KeyDown(Key::Escape), &mut ctx);
        assert_eq!(t, Transition::Replace(ScreenId::Movie(Film::Intro)));
        assert_eq!(game.prefs, Prefs { experience_asked: true, ..Prefs::default() });
    }

    /// Ablation: `if !self.first { return Transition::Stay; }` in `leave`.
    #[test]
    fn in_a_game_a_card_sets_its_rows_and_the_box_stays_until_ok_or_a_right_click() {
        let (mut game, assets) = (Game::new(1), Assets::placeholder());
        game.prefs.experience_asked = true;
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        let mut screen = ExperienceScreen::new(false);
        assert_eq!(screen.selected(), None, "nothing is lit until the pointer is on a card");
        assert_eq!(screen.handle(Event::KeyDown(Key::Enter), &mut ctx), Transition::Stay);
        assert_eq!(Experience::of(&ctx.game.prefs), None);
        let (x, y) = mid(Experience::Classic);
        assert_eq!(screen.handle(Event::Click { x, y }, &mut ctx), Transition::Stay);
        assert_eq!(Experience::of(&ctx.game.prefs), Some(Experience::Classic));
        assert_eq!(screen.handle(Event::Release { x, y }, &mut ctx), Transition::Stay);
        assert_eq!(screen.handle(Event::Release { x: OK.x + 2, y: OK.y + 2 }, &mut ctx), Transition::Pop);
        assert_eq!(screen.handle(Event::RightClick { x, y }, &mut ctx), Transition::Pop);
    }

    #[test]
    fn the_cards_and_ok_lie_inside_the_box_and_apart() {
        let (bx, by, cols, rows) = BOX;
        let inside = Rect::new(bx + 16, by + 16, cols * 16 - 32, rows * 16 - 32);
        let [a, b] = Experience::ALL.map(card);
        for r in [a, b, OK] {
            assert!(inside.contains(r.x, r.y) && inside.contains(r.x + r.w - 1, r.y + r.h - 1), "{r:?}");
        }
        assert!(a.x + a.w <= b.x);
        assert!(OK.y >= a.y + a.h, "OK is under the cards, not on one");
    }

    /// Ablation: the `Item::Experience` arm of `DropdownScreen::run`.
    #[test]
    fn the_last_item_of_the_options_menu_opens_the_box() {
        let (mut game, assets) = (Game::new(1), Assets::placeholder());
        let mut ctx = Ctx { game: &mut game, assets: &assets };
        let last = MENUS[1].items.len() - 1;
        let r = row_rect(&titles(&ctx), 1, MENUS[1].items[last].0);
        let t = DropdownScreen::new(1).handle(Event::Click { x: r.x + 4, y: r.y + 4 }, &mut ctx);
        assert_eq!(t, Transition::Replace(ScreenId::Experience(false)));
    }
}
