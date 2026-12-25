//! The Modern battle controls' gestures and keys, Help ▸ *Battle controls* in a Modern battle.
//! `[I]` ours, C272, issue 205: the original has one scheme and no such list. The rows are
//! from `docs/battle-controls.md` §6, as built in `methods/modern.rs` and `methods/modern_keys.rs`.

use l2_view::Canvas;

use super::help::{BOX, OK, ROW_H};
use crate::input::{Event, Rect};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::shell::{font, Pen};

/// The Help menu's row; the option that turns the scheme on has the same name.
pub const CAPTION: &str = "Battle controls";
pub const HEADING: &str = "Modern battle controls";

/// The help window's box, 8 lower: clear of the menu bar's words.
const BOX_Y: i32 = BOX.1 + 8;
const HEADING_Y: i32 = 40;
const TOP: i32 = 64;
const GESTURE_X: i32 = 56;
const DOES_X: i32 = 232;

/// A gesture and what it does; an empty second half is a section's name.
pub const ROWS: [(&str, &str); 24] = [
    ("Select", ""),
    ("Click a man", "Him alone"),
    ("Double click", "His whole unit"),
    ("Ctrl + click", "All of his kind in view"),
    ("Drag a box", "The men inside it"),
    ("Click empty ground", "Nobody"),
    ("Shift + any of these", "Add them; Shift + click also drops"),
    ("Click a unit's banner", "Only its selected men"),
    ("F2", "The whole army"),
    ("Ctrl or Shift + 1 to 9", "Store a group, or add to it"),
    ("1 to 9", "Select a group; twice, view it"),
    ("Order the selected men", ""),
    ("Right click", "Move, or attack an enemy"),
    ("A, then click", "Attack-move; right click cancels"),
    ("Shift + right click", "Queue the order"),
    ("S or H", "Stop, or hold"),
    ("L or C", "Line, or column"),
    ("M", "Merge into one unit"),
    ("Battle", ""),
    ("G", "Everyone charges, once a battle"),
    ("Space", "Pause the battle; orders still work"),
    ("+ or -", "Faster, or slower, playing alone"),
    ("Arrows", "Move the view"),
    ("Z", "Zoom, except in a network game"),
];

pub struct BattleKeysScreen;

impl Screen for BattleKeysScreen {
    fn id(&self) -> ScreenId {
        ScreenId::BattleKeys
    }

    fn title(&self, _ctx: &Ctx) -> String {
        HEADING.into()
    }

    /// C296 `[D]`: centred, as the help window whose box this is.
    fn frame(&self) -> crate::screen::Frame {
        crate::screen::Frame::Centred
    }

    fn handle(&mut self, event: Event, _ctx: &mut Ctx) -> Transition {
        match event {
            // arm: ours/battle-keys-close left-press
            Event::Click { x, y } if Rect::new(OK.0, OK.1, 24, 24).contains(x, y) => Transition::Pop,
            Event::RightClick { .. } => Transition::Pop,
            _ => Transition::Stay,
        }
    }

    fn draw(&mut self, ctx: &Ctx, canvas: &mut Canvas) {
        let pen = Pen {
            assets: &ctx.assets.shell,
            ink: &ctx.assets.ink,
            chrome: ctx.assets.chrome.as_ref(),
            shadow: Some(font::SHADOW),
            caps: None,
        };
        pen.window(canvas, BOX.0, BOX_Y, BOX.2, BOX.3, 0);
        pen.heading(canvas, GESTURE_X, HEADING_Y, HEADING, font::TEXT);
        for (i, (gesture, does)) in ROWS.iter().enumerate() {
            let y = TOP + i as i32 * ROW_H;
            let colour = if does.is_empty() { font::HIGHLIGHT } else { font::TEXT };
            pen.body(canvas, GESTURE_X, y, gesture, colour);
            pen.body(canvas, DOES_X, y, does, font::TEXT);
        }
        pen.ok_button(canvas, OK.0, OK.1, 0);
    }
}

#[cfg(test)]
#[path = "battle_keys_tests.rs"]
mod tests;
