use super::*;
use super::super::*;
use crate::input::Event;

impl Machine {
    /// #121: `Screen_FrameInput` (`0x0042FF10`) epilogue, `00420000.c:7702-7712` [V]:
    /// a left or right press on any screen but `0x12` runs `FUN_004323FE` →
    /// `Minimap_Click` (`0x0043253A`); a hit sets `g_screenId = 0`. One check for
    /// every box, which says through `Screen::on_minimap` whether it takes part.
    ///
    /// `[D]` C296: the raster is tested where the player sees it, in the columns
    /// of the nearest page at or below the deciding screen, or the map's.
    pub(super) fn minimap_press(&mut self, event: Event, at: &[i32], ctx: &mut Ctx) -> bool {
        let (right, x, y) = match event {
            Event::Click { x, y } => (false, x, y),
            Event::RightPress { x, y } => (true, x, y),
            _ => return false,
        };
        // The scroll's buttons never reach the raster and it passes the rest
        // (`message-ok-dismiss`), so the tip's host decides, as in `tip_origin`.
        let Some(top) = self.stack.iter().rposition(|s| s.id() != ScreenId::Message) else {
            return false;
        };
        let Some(map) = self.stack.iter().rposition(|s| s.id() == ScreenId::Campaign) else {
            return false;
        };
        // `FUN_004323FE` calls `Minimap_Click` only when `g_battlePhase == 0`.
        if map == top || self.stack[map + 1..=top].iter().any(|s| s.id() == ScreenId::Battlefield) {
            return false;
        }
        let base = (map..=top).rev().find(|&i| !self.stack[i].frame().is_overlay()).unwrap_or(map);
        let mx = x - at[base];
        if !l2_view::chrome::minimap_hit_area().contains(mx, y) {
            return false;
        }
        let Some(t) = self.stack[top].on_minimap(right, ctx) else {
            return false;
        };
        let (depth, t) = if t == Transition::Pass {
            let e = if right { Event::RightPress { x: mx, y } } else { Event::Click { x: mx, y } };
            (map, self.stack[map].handle(e, ctx))
        } else {
            (top, t)
        };
        self.clicks = self.clicks.wrapping_add(self.stack[depth].take_clicks() as u32);
        self.autosave |= self.stack[depth].take_autosave();
        self.apply_at(depth, t);
        true
    }
}
