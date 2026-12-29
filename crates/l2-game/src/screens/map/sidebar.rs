use super::*;
use l2_view::campaign::PANEL_X;
use l2_view::chrome::{self, MinimapMode};
use crate::input::Rect;

/// **`g_minimapModeButtons` (`0x004DC620`) — the four icons in the strip beside
/// the minimap**, `Misc_cty` frame `0x5C` (29 × 123) at (611, 32).
///
/// `FUN_0043292D` tests them at offset (610, 32) and `Minimap_ModeButton`
/// (`0x0043AB76`) handles all four.
///
/// The top three switch `g_minimapMode` — 1 the labour rating, 2 the food
/// rating, 3 happiness — which recolours the minimap from a second ramp
/// (`g_minimapRatingRamp`, `0x004D28F8`, transcribed as
/// [`chrome::MINIMAP_RATING_RAMP`]). The fourth is **the zoom toggle** in mode
/// 0 and **the way back out of an overlay** in every other mode; it is the
/// control `docs/screens.md` §7 says we replaced with the `Z` key.
///
/// **`L2.eng` does have words for them, and this comment said it did not.** The
/// original's tooltip layer (`FUN_00476E95`, gated on `g_optToolTips`) resolves
/// the three mode buttons through `FUN_00477320` to tip ids 2, 3 and 4 and
/// draws group **220** at those indices: *"Labour, red if needed, purple if
/// idle."*, *"Ration status"* and *"Overall happiness"* — with *"Overview map"*
/// on the fourth button and *"Return census map to empire mode"* (index 31) once
/// an overlay is up. `docs/draws-map.md` §5.1, **C86**. The status line stays
/// ours; the tips themselves are drawn
/// from the player's own group 220 by [`crate::tooltip`], which reads
/// [`MapScreen::minimap_mode`] through [`Screen::minimap_mode`].
pub(super) fn minimap_mode_name(mode: MinimapMode) -> &'static str {
    match mode {
        MinimapMode::Owner => "OWNERS",
        MinimapMode::Labour => "LABOUR",
        MinimapMode::Food => "FOOD",
        MinimapMode::Happiness => "HAPPINESS",
    }
}

impl SidebarButton {
    pub const fn rect(&self) -> Rect {
        Rect::new(PANEL_X + self.x, chrome::PANEL_STATUS_Y, self.w, SIDEBAR_H)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarAction {
    Screen(u8),
}

pub fn split_from_click(x: i32, current: i32) -> i32 {
    let next = if x < 531 {
        current - 4
    } else if x >= 594 {
        current + 4
    } else {
        ((x - 531) * 2) & 0xFC
    };
    next.clamp(0, 100)
}

