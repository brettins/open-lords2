use super::super::*;
use crate::input::Event;
use crate::message::{category, Prompt};
use crate::screens::map::{END_TURN_BUTTON, PANEL};

impl Machine {
    /// `[D]` C465, `Prefs::boxes_hold`: whether a press the letter at `depth` did not take stops there.
    /// `[V]` the original passes it down: `Msg_HandleInput` (`0x0047685D`) returns 0 and `Screen_FrameInput`
    /// (`0x0042FF10`, `00420000.c:6787`) goes on. A plain letter leaves the map its click, `Msg_DismissUnlessQuestion`
    /// (`0x00476710`). A lord's request leaves the side panel, so the court can be read first: the letter is set aside
    /// and comes back. Where the player keeps B357 it would be lost, so the side panel is held. End turn is held under
    /// every letter: `Turn_End` (`0x0043AC23`) dismisses it `[V]`.
    /// The floating label of `Industry_ToggleFromMap` (`0x0043D309`), category 4, has no button and in single player no
    /// end (`Msg_Pump`, `0x00472E46`) `[V]`: it holds nothing.
    // arm: ours/letter-holds-the-screen left-press
    pub(super) fn letter_holds(&self, event: Event, origins: &[i32], depth: usize, ctx: &Ctx) -> bool {
        let (Event::Click { x, y } | Event::DoubleClick { x, y } | Event::RightPress { x, y } | Event::Release { x, y }) = event
        else {
            return false;
        };
        if !ctx.game.prefs.boxes_hold || self.stack[depth].id() != ScreenId::Message {
            return false;
        }
        let Some(letter) = ctx.game.messages.open().filter(|r| r.category != category::TIP) else {
            return false;
        };
        let Some(under) = depth.checked_sub(1).filter(|&d| self.stack[d].id() == ScreenId::Campaign) else {
            return true;
        };
        // The map's release ends its held slider; the village's closes it.
        if matches!(event, Event::Release { .. }) {
            return false;
        }
        let x = x - origins[under];
        match letter.answer_widgets() {
            None => x >= l2_view::campaign::PANEL_X || y < l2_view::campaign::TOP_BAR_H,
            Some(prompt) if prompt != Prompt::Garrison && ctx.game.presentation_quirks.letters_wait_to_be_read => {
                !PANEL.contains(x, y) || END_TURN_BUTTON.contains(x, y)
            }
            Some(_) => true,
        }
    }
}
