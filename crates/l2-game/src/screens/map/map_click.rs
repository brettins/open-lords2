use super::*;

impl MapScreen {
    /// `Map_Click` (`0x0043CE1A`), which `Screen_FrameInput` (`0x0042FF10`) reaches after the
    /// sidebar, the strips and the zoom [V].
    pub(super) fn map_click(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> Transition {
        self.ensure(ctx);
        // `Map_ZoomInAtTile` (`0x004350A1`) centres the near view on
        // the picked tile with the same `col - 4`, `(row & ~1) - 12`
        // arithmetic as `Map_CentreOnTile`, which is
        // [`MapScreen::centre_on_tile`].
        //
        // arm: 0x0042FF10/map-zoom-in-at-tile left-press
        // B329 fixed: the click is the open letter's.
        let letters = ctx.game.presentation_quirks.far_click_closes_letter && ctx.game.messages.is_open();
        if self.selected_unit.is_none() && self.zoom.id == FAR.id && !letters {
            if let Some((tx, ty)) = self.pick_tile(x, y) {
                self.set_zoom(ctx, NEAR);
                self.centre_on_tile(tx as usize, ty as usize);
                self.status = "ZOOMED IN".into();
                // Map_ZoomInAtTile 00430000.c:2522 `DAT_0052afa4 = 1`; Map_Click :7770
                // swallows the release (`DAT_0052afa4 = 0`), no dismiss [V].
                ctx.game.map_click_latch = true;
                return Transition::Stay;
            }
        }
        // Map_Click 00430000.c:7670 tests `DAT_0052afa4` before anything else [V].
        if ctx.game.map_click_latch && self.pick_tile(x, y).is_some() {
            ctx.game.map_click_latch = false;
            return Transition::Stay;
        }
        // Screen_FrameInput 0x0042FF10 reaches Map_Click only after Sidebar_ButtonClicked,
        // the strips and the zoom [V]; Map_Click 0x0043CE1A is `if (g_messageGroup == 0)
        // {…} else { Msg_DismissUnlessQuestion(); }`, so the click does nothing else [V].
        // arm: 0x00476710/map-click-dismiss left-release
        if let Some(t) = map_click_dismiss(ctx) {
            return t;
        }
        if let Some(unit) = self.selected_unit {
            if !ctx.game.is_players_unit(unit) {
                self.cancel_move_selection();
            // arm: 0x0042FF10/move-order-confirm left-press
            } else if let Some(dest) = self.pick_tile(x, y) {
                return self.confirm_move_order(ctx, unit, dest);
            } else {
                self.cancel_move_selection();
                return Transition::Stay;
            }
        }
        // Map_Click 0x0043CE1A: Map_ResolvePick 0x0046D5FE, then one dispatch (C311).
        if let Some(p) = self.pick_at(&Ctx { game: ctx.game, assets: ctx.assets }, x, y) {
            return self.click_pick(ctx, p, (x, y));
        }
        Transition::Stay
    }
}

/// Msg_DismissUnlessQuestion 0x00476710; a game-over letter's `Msg_Dismiss` (`00470000.c:2444`)
/// ends in `Campaign_EnterConquest(); g_screenId = 0x1C`. `None`: no message was open.
fn map_click_dismiss(ctx: &mut Ctx) -> Option<Transition> {
    if !ctx.game.messages.is_open() {
        return None;
    }
    let closed = crate::message::dismiss_unless_question(ctx.game);
    Some(closed.and_then(|d| d.end_screen()).unwrap_or(Transition::Stay))
}
