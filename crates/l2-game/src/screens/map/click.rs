//! `Map_Click` (`0x0043CE1A`) after `Map_ResolvePick`: one dispatch on the [`Pick`]. C311.

use super::*;
use l2_kingdom::map::flags;
use l2_kingdom::UnitKind;

impl MapScreen {
    /// ```c
    /// /* 0x0043CE1A, after Map_ResolvePick */
    /// if (unit && units[unit].kind == 1) { if (owner == g_localPlayer) …siege or Panel_MoveButton… }
    /// else if (unit && units[unit].kind == 3) …the merchant…
    /// else if (flags & 0x80) { if (mine) …select, the industry ladder… else Msg(0x70); }
    /// else if (flags & 0x40) { if (mine) …the village… }
    /// else if ((flags & 0x20) && mine) …screen 4…
    /// ```
    ///
    /// A mob or a transport falls through to the flags [V].
    pub(super) fn click_pick(&mut self, ctx: &mut Ctx, p: Pick, (x, y): (i32, i32)) -> Transition {
        let kind = ctx.game.kingdom.campaign.units.get(p.unit).map(|u| u.kind);
        if p.unit != 0 && kind == Some(UnitKind::Army) {
            if ctx.game.is_players_unit(p.unit) {
                return self.click_unit(ctx, p.unit);
            }
            self.status = "NOT YOUR UNIT".into();
            return Transition::Stay;
        }
        if p.unit != 0 && kind == Some(UnitKind::Merchant) {
            return self.click_merchant(ctx, p.unit, p.county);
        }
        let mine = ctx.game.is_players(p.county);
        if p.flags & flags::SETTLEMENT != 0 {
            if !mine {
                Self::no_right_of_rule(ctx);
                return Transition::Stay;
            }
            // arm: 0x0043CE1A/industry-toggle left-release
            if p.county != ctx.game.selected {
                let Some(&town) = Self::town(ctx, p.county).first() else {
                    self.status = "THAT COUNTY HAS NO TOWN".into();
                    return Transition::Stay;
                };
                let (tx, ty) = l2_kingdom::map::coords(town);
                ctx.game.select(p.county);
                self.centre_on_tile(tx as usize, ty as usize);
            }
            match industry::map_toggle_for_graphic(p.graphic) {
                // [D] C454, ours: the panel `Screen_FrameInput` (`0x0042FF10`, `00420000.c:6816`) opens on a right release, in place of the switch.
                Some(industry::MapToggle::Castle) if ctx.game.prefs.castle_opens => {
                    return Transition::Push(ScreenId::Info(crate::screens::info::Target::Tile(p.tile)));
                }
                Some(what) => {
                    let county = p.county as usize;
                    let on = ctx.issue(crate::command::ToggleIndustry { county, what });
                    // C282: the map's x 0 is frame column `-left()`.
                    let group = industry::toggle_message_group(what, on);
                    crate::message::post_tip(ctx.game, group, (x - self.left(), crate::screen::nav::on_the_map(y)));
                    self.status = format!("{} {}", toggle_name(what), if on { "ON" } else { "OFF" });
                }
                None => self.status = "NOTHING TO SWITCH THERE".into(),
            }
            return Transition::Stay;
        }
        // arm: 0x0043CE1A/village left-release
        if p.flags & flags::CASTLE != 0 {
            return if mine { self.open_village(ctx, p.county, p.tile) } else { Transition::Stay };
        }
        // ```c
        // if ((flags & 0x20) && g_counties[pickedCounty].owner == g_localPlayer) {
        //     _DAT_005681CC = 3; g_screenId = 4; FUN_0041B032();
        // }
        // ```
        //
        // arm: 0x0043CE1A/field-brush left-release
        if p.flags & flags::FARMLAND != 0 && mine {
            return Transition::Push(ScreenId::Info(crate::screens::info::Target::Tile(p.tile)));
        }
        // `docs/decisions.md` C61: the original's last statement is `else { DAT_0056D64C = 0; }`.
        Transition::Stay
    }
}
