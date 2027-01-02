use super::super::*;
use crate::input::Event;
use crate::screens::battlefield::BattlefieldScreen;

impl Machine {
    /// #121: `Screen_FrameInput` (`0x0042FF10`) epilogue, `00420000.c:7702-7712` [V]:
    /// a press on any screen but `0x12` that the screen's arm did not take runs `FUN_004323FE` →
    /// `Minimap_Click` (`0x0043253A`); a hit sets `g_screenId = 0`. One check for every box, which
    /// says through `Screen::on_minimap` whether its arm falls through to it (#124).
    /// `Minimap_Click` returns 0 while `g_mouseRightPressed` is set (`00430000.c:268`) [V], so only
    /// a left press hits (#125).
    /// `[D]` #448: the raster is asked before the screen's `handle`. `[V]` the original runs `Screen_HandleInput`'s
    /// (`0x004BA9C8`) tables and the arm first (`00420000.c:6788`), and no control of a screen that passes the press is
    /// over the raster (`tests/right_column/press_order.rs`) but `0x2E`'s, which takes a press anywhere (`:7500`);
    /// the epilogue then returns to the map (`:7709`), so the order cannot be seen.
    /// #494: over a battlefield the same press is `BattleMap_Click`'s (`0x00432443`), from either button [V];
    /// `turn_clock::passes_the_overview_press` says under which boxes.
    ///
    /// `[D]` C296: the raster is tested where the player sees it, in the columns
    /// of the nearest page at or below the deciding screen, or the map's.
    pub(super) fn minimap_press(&mut self, event: Event, at: &[i32], ctx: &mut Ctx) -> bool {
        // [D] C465: an open box takes this press; the village and the county panels pass it down themselves.
        if ctx.game.prefs.boxes_hold {
            return false;
        }
        // The scroll's buttons never reach the raster or the overview and it passes the rest
        // (`message-ok-dismiss`), so the tip's host decides, as in `tip_origin`.
        let Some(top) = self.stack.iter().rposition(|s| s.id() != ScreenId::Message) else {
            return false;
        };
        if let Some(field) = self.stack[..=top].iter().rposition(|s| s.id() == ScreenId::Battlefield) {
            return field < top
                && crate::turn_clock::passes_the_overview_press(self.stack[top].id())
                && BattlefieldScreen::press_under_a_box(ctx, event.map_x(|x| x - at[field]));
        }
        let Event::Click { x, y } = event else {
            return false;
        };
        let Some(map) = self.stack.iter().rposition(|s| s.id() == ScreenId::Campaign) else {
            return false;
        };
        // `FUN_004323FE` calls `Minimap_Click` only when `g_battlePhase == 0`.
        // [V] #127: `NetCmd_ReadStartBattle` (`0x00444A9B`) runs `Battle_Start` with no seat test, so a seat on
        // neither side is at phase 2 too. [D] ours keeps it on its map (`command::concerns`), where the press works.
        if map == top {
            return false;
        }
        let base = (map..=top).rev().find(|&i| !self.stack[i].frame().is_overlay()).unwrap_or(map);
        let (mx, y) = self.map_place((x, y), at[base], ctx);
        if !l2_view::chrome::minimap_hit_area().contains(mx, y) {
            return false;
        }
        let Some(t) = self.stack[top].on_minimap(ctx) else {
            return false;
        };
        let (depth, t) = if t == Transition::Pass {
            (map, self.stack[map].handle(Event::Click { x: mx, y }, ctx))
        } else {
            (top, t)
        };
        self.clicks = self.clicks.wrapping_add(self.stack[depth].take_clicks() as u32);
        self.autosave |= self.stack[depth].take_autosave();
        self.apply_in(ctx, depth, t);
        true
    }
}
