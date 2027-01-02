mod layout_tests;
mod interaction_tests;
mod timing_tests;
mod sound_tests;
mod close_tests;
mod ours_rows_tests;
mod size_rows_tests;
mod battlefield_page_tests;

use super::*;
use l2_game::game::Prefs;
use l2_game::input::Event;
use l2_game::screen::{Ctx, Machine, Screen, ScreenId, Transition};
use l2_game::screens::options::{self, OptionsScreen, Page, Setting};
