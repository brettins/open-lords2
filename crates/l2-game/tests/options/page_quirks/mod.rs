#![allow(unused_imports)]

mod quirk_tests;
pub use quirk_tests::*;
mod online_tests;
mod scroll_tests;
mod detail_tests;
mod wording_tests;

use super::*;
use super::widget_tests::*;
use l2_game::game::{Assets, Prefs, PRESENTATION};
use l2_game::input::{Event, Key};
use l2_game::press;
use l2_game::screen::{Ctx, Machine, Screen, ScreenId, Transition};
use l2_game::screens::options::{self, OptionsScreen, Page, Setting};
use l2_game::Game;
use l2_kingdom::{Quirk, Quirks};

pub(crate) fn arrow(screen: &mut OptionsScreen, game: &mut Game, assets: &Assets, down: bool) {
    let (x, y, _) = options::QUIRK_SCROLL[usize::from(down)];
    let (x, y) = (x + 12, y + 12);
    click(screen, game, assets, x, y);
    let mut ctx = Ctx { game, assets };
    screen.handle(Event::Release { x, y }, &mut ctx);
}

pub(crate) fn reveal(screen: &mut OptionsScreen, game: &mut Game, assets: &Assets, row: usize) -> usize {
    let at = options::quirk_items().iter().position(|it| *it == options::QuirkItem::Bug(row)).expect("a bug's line");
    loop {
        if let Some(slot) = screen.quirk_slot(row) {
            return slot;
        }
        let top = screen.quirk_top();
        arrow(screen, game, assets, at >= top);
        assert_ne!(screen.quirk_top(), top, "the arrow did not scroll toward row {row}");
    }
}

/// #276: a bug's row, scrolled into view.
pub(crate) fn hit(screen: &mut OptionsScreen, game: &mut Game, assets: &Assets, row: usize) -> l2_game::input::Rect {
    let slot = reveal(screen, game, assets, row);
    OptionsScreen::quirk_hit(false, screen.quirk_top(), slot)
}
