#![allow(unused_imports)]

mod quirk_tests;
pub use quirk_tests::*;
mod scroll_tests;

use super::*;
use super::widget_tests::*;
use l2_game::game::{Assets, Prefs, PRESENTATION};
use l2_game::input::{Event, Key};
use l2_game::press;
use l2_game::screen::{Ctx, Machine, Screen, ScreenId, Transition};
use l2_game::screens::options::{self, OptionsScreen, Page, Setting};
use l2_game::Game;
use l2_kingdom::{Quirk, Quirks};

/// Presses an arrow and lets go, as a player does.
pub(crate) fn arrow(screen: &mut OptionsScreen, game: &mut Game, assets: &Assets, down: bool) {
    let (x, y, _) = options::QUIRK_SCROLL[usize::from(down)];
    let (x, y) = (x + 12, y + 12);
    click(screen, game, assets, x, y);
    let mut ctx = Ctx { game, assets };
    screen.handle(Event::Release { x, y }, &mut ctx);
}

/// Scrolls `row` into view with the arrows and returns its slot.
pub(crate) fn reveal(screen: &mut OptionsScreen, game: &mut Game, assets: &Assets, row: usize) -> usize {
    loop {
        let top = screen.quirk_top();
        if (top..top + options::QUIRK_ROWS).contains(&row) {
            return row - top;
        }
        arrow(screen, game, assets, row >= top);
        assert_ne!(screen.quirk_top(), top, "the arrow did not scroll toward row {row}");
    }
}

