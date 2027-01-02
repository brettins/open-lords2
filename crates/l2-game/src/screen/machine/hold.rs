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
        let (x, y) = self.map_place((x, y), origins[under], ctx);
        match letter.answer_widgets() {
            None => y < crate::screen::nav::UNDER && crate::screen::nav::on_the_frame(x, y),
            Some(prompt) if prompt != Prompt::Garrison && ctx.game.presentation_quirks.letters_wait_to_be_read => {
                !PANEL.contains(x, y) || END_TURN_BUTTON.contains(x, y)
            }
            Some(_) => true,
        }
    }

    /// `[D]` C465: whether a press at the pointer gets past an open box, so that the tip of what is there may show.
    /// `[V]` the original's tips follow `DAT_004D6FB8` alone, which holds `0x1E`: *Retreat?* and *Autocalc battle?* get the
    /// campaign's tips in a battle. A letter that is open changes no screen byte, so it keeps the tips of what it covers, but
    /// for a tip screen's: `Tip_Show` (`0x00476DA9`) writes `0x27`. A letter's film (`Smk_Play`, `0x0042D91B`) comes after it closes.
    /// The village passes the panel's buttons only while idle, `0x02` (`Screen_FrameInput`, `0x0042FF10`, `00420000.c:6825`).
    pub(super) fn tips_reach(&self, ctx: &Ctx) -> bool {
        if !ctx.game.prefs.boxes_hold {
            return true;
        }
        let Some(top) = self.stack.len().checked_sub(1) else { return false };
        let (x, y) = self.pointer;
        if self.letter_holds(Event::Click { x, y }, &self.placed(ctx.assets.frame_w).origins, top, ctx) {
            return false;
        }
        // C451: the top bar's season arrow is the map's own, outside the panel.
        let (x, y) = self.map_place((x, y), self.tip_origin(ctx.assets.frame_w), ctx);
        let panel = x >= l2_view::campaign::PANEL_X && y < crate::screen::nav::UNDER;
        match self.stack.iter().rev().find(|s| s.id() != ScreenId::Message) {
            Some(s) => match s.id() {
                ScreenId::Village(_) => panel && s.mode_screen_id() == Some(0x02),
                ScreenId::County(..) => panel,
                id => matches!(id, ScreenId::Campaign | ScreenId::Battlefield),
            },
            None => false,
        }
    }
}
