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
        if self.selected_unit.is_none() && self.zoom.id == FAR.id {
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
        // `Map_HoverUnitTarget` collects a plane-0 `0x80` tile with
        // terrain above `0x14` as a target for the selected army —
        // as `g_hoverGarrisonCounty` when the county is the mover's
        // and as `g_hoverSiegeCounty` when it is not, raising
        // `L2.eng` 10/7 *"Garrison castle?"* or 10/8 *"Besiege
        // castle?"*. The original never offers the garrison itself,
        // because **it does not draw a garrisoned unit at all** — it
        // flies a flag over the castle instead. Ours draws a hollow
        // marker so a player can see his men are in there.
        let castle_target = self.pick_tile(x, y).filter(|&(tx, ty)| {
            let map = &ctx.game.kingdom.campaign.map;
            map.has(tx, ty, l2_kingdom::map::flags::SETTLEMENT)
                && map.terrain_at(tx, ty) > l2_kingdom::map::terrain::CASTLE_PLOT
        });
        if let (Some(unit), Some(dest)) = (self.selected_unit, castle_target) {
            if ctx.game.is_players_unit(unit) {
                return self.order_march(ctx, unit, dest);
            }
        }
        if let Some(unit) = self.unit_at(&Ctx { game: ctx.game, assets: ctx.assets }, x, y)
        {
            return self.click_unit(ctx, unit);
        }
        let county = self.county_at(x, y);
        if county != 0 && ctx.game.is_players(county) {
            // arm: 0x0043CE1A/industry-toggle left-release
            if let Some(tile) = self.settlement_at(ctx, county, x, y) {
                if county != ctx.game.selected {
                    let Some(&town) = Self::town(ctx, county).first() else {
                        self.status = "THAT COUNTY HAS NO TOWN".into();
                        return Transition::Stay;
                    };
                    let (tx, ty) = l2_kingdom::map::coords(town);
                    ctx.game.select(county);
                    self.centre_on_tile(tx as usize, ty as usize);
                }
                let terrain = ctx.game.kingdom.campaign.map.terrain[tile];
                match industry::map_toggle_for_graphic(terrain) {
                    Some(what) => {
                        let on = ctx.issue(crate::command::ToggleIndustry { county: county as usize, what });
                        // C282: the map's x 0 is frame column `-left()`.
                        let group = industry::toggle_message_group(what, on);
                        crate::message::post_tip(ctx.game, group, (x - self.left(), y));
                        self.status = format!(
                            "{} {}",
                            toggle_name(what),
                            if on { "ON" } else { "OFF" }
                        );
                    }
                    None => self.status = "NOTHING TO SWITCH THERE".into(),
                }
                return Transition::Stay;
            }
            // arm: 0x0043CE1A/village left-release
            if let Some(tile) = self.tile_at(x, y, Self::town(ctx, county).into_iter())
            {
                return self.open_village(ctx, county, tile);
            }
            // ```c
            // if ((flags & 0x20) && g_counties[pickedCounty].owner == g_localPlayer) {
            //     _DAT_005681CC = 3; g_screenId = 4; FUN_0041B032();
            // }
            // ```
            //
            // arm: 0x0043CE1A/field-brush left-release
            if let Some((tx, ty)) = self.pick_tile(x, y) {
                let tile = l2_kingdom::map::index(tx, ty);
                let map = &ctx.game.kingdom.campaign.map;
                if map.flags[tile] & l2_kingdom::map::flags::FARMLAND != 0
                    && ctx.game.is_players(map.county[tile])
                {
                    return Transition::Push(ScreenId::Info(
                        crate::screens::info::Target::Tile(tile),
                    ));
                }
            }
        } else if county != 0 && self.settlement_at(ctx, county, x, y).is_some() {
            // `(g_pickedTileFlags & 0x80)`, the owner test inside it.
            Self::no_right_of_rule(ctx);
            return Transition::Stay;
        }
        // A click that reaches here — plain ground, sea, a county
        // that is not yours, your own county away from its town, its
        // fields and its buildings — falls out of the bottom having
        // changed nothing at all. The last statement in the original
        // is `else { DAT_0056D64C = 0; }`, a scroll latch.
        //
        // `docs/decisions.md` C61.
        let _ = county;
        Transition::Stay
    }
}

/// Msg_DismissUnlessQuestion 0x00476710; a game-over letter's `Msg_Dismiss` (`00470000.c:2444`)
/// ends in `Campaign_EnterConquest(); g_screenId = 0x1C`. `None`: no message was open.
fn map_click_dismiss(ctx: &mut Ctx) -> Option<Transition> {
    if !ctx.game.messages.is_open() {
        return None;
    }
    Some(match crate::message::dismiss_unless_question(ctx.game) {
        Some(crate::message::Dismissal::GameOver(_)) => Transition::Replace(ScreenId::Conquest),
        _ => Transition::Stay,
    })
}
