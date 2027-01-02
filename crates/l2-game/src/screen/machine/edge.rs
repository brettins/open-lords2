use super::super::*;
use crate::input::Event;

impl Machine {
    /// `Screen_FrameInput` (`0x0042FF10`): a non-zero `Map_EdgeScroll` (`0x00432221`) ends the frame's
    /// input on the campaign map (`00420000.c:6791-6793`; the move-order arm `0x10`, `:7325`) and, past
    /// `Menu_OpenDropdown`, on the battlefield `0x29` (`:7421`) [V]. It returns 1 for any pointer edge,
    /// whether or not the throttle let the step through. Mouse-up events pass `[D]`: the original's
    /// release handlers do not run on an edge frame, but ours also end held presses (C325). #132.
    pub(super) fn edge_ends_input(&self, event: Event, shown: (i32, i32), ctx: &Ctx) -> bool {
        let (Event::Click { x, y }
        | Event::DoubleClick { x, y }
        | Event::RightClick { x, y }
        | Event::RightPress { x, y }) = event
        else {
            return false;
        };
        // [D] C300: a pointer outside the shown columns is no edge, as in `Machine::scroll_dir`.
        if !(shown.0..shown.1).contains(&x) {
            return false;
        }
        let Some(top) = self.stack.iter().rev().find(|s| s.id() != ScreenId::Message) else {
            return false;
        };
        // arm: 0x0042FF10/edge-ends-the-maps-input left-press
        // arm: 0x0042FF10/edge-ends-the-battlefields-input left-press
        let battle = match top.id() {
            ScreenId::Campaign if matches!(top.mode_screen_id(), None | Some(0x10)) => false,
            ScreenId::Battlefield
                if ctx.game.battle.as_ref().is_some_and(|b| b.mode == crate::battlefield::Mode::Field) =>
            {
                true
            }
            _ => return false,
        };
        // [D] ours, C470: a press on a menu word at the screen's edge is the menu's. `0x29` tests `Menu_OpenDropdown`
        // before `Map_EdgeScroll` (`00420000.c:7421`), screen 0 after it (`:6791`) [V].
        // The move-order arm `0x10` opens no menu at all (`:7325`) [V]; ours opens it there, at the edge as elsewhere on the bar.
        let (bx, by) = self.map_place((x, y), -crate::screens::menubar::bar_left(ctx), ctx);
        if matches!(event, Event::Click { .. }) && crate::screens::menubar::title_at(ctx, bx, by).is_some() {
            return false;
        }
        crate::edge_scroll::dir(Some((x, y)), shown, ctx.game.messages.is_open(), ctx.game.map_zoom_far && !battle)
            .is_some()
    }
}
