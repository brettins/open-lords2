#![allow(unused_imports)]
use super::*;
use super::types::*;
use sidebar::*;
use helpers::*;
use l2_kingdom::field::FieldType;
use l2_kingdom::industry;
use l2_formats::maps::Plane;
use l2_view::campaign::{self, Dir, Lattice, Viewport, Zoom, FAR, NEAR, PANEL_W, PANEL_X};
use l2_view::chrome::{self, Minimap, MinimapMode, MinimapTint};
use l2_view::village;
use l2_view::{text, Canvas, Clip, Ink, Tags};
use crate::input::{Event, Key, Rect};
use crate::press::Press;
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::battlefield::{
    BOX_SET, CONFIRM_BOX, CONFIRM_COLS, CONFIRM_NO_FRAME, CONFIRM_ROWS, CONFIRM_WIDGETS,
    CONFIRM_YES_FRAME, GROUP_CONFIRM,
};
use crate::screens::county;
use crate::screens::menubar;
use crate::screens::saveload::Mode as SaveLoadMode;
use crate::turn;
use crate::shell::{font, Pen};
use crate::widget;
use paint::*;

/// `L2.eng` group 101 — the sixty map names `g_scenarioIndex` indexes, the same
/// group `ScenarioList_Draw` and `Screen_DrawConquest` read.
pub(super) const FAR_BOX_MAP_GROUP: usize = 101;
const FAR_BOX_YEAR_GROUP: usize = 34;
pub(super) const FAR_BOX_YEAR_LABEL: usize = 0;
pub(super) const FAR_BOX_ADVICE: usize = 1;
pub(crate) const FAR_BOX_Y: i32 = 0x1A8;
pub(crate) const FAR_BOX_NAME_X: i32 = 0x40;
pub(crate) const FAR_BOX_YEAR_LABEL_X: i32 = 0x50;
pub(super) const FAR_BOX_YEAR_X: i32 = 0x60;
pub(super) const FAR_BOX_ADVICE_X: i32 = 0x50;
pub(crate) const FAR_BOX_ADVICE_Y: i32 = 0x1C6;

/// One of group 34's two strings, **as the player's own file spells them**, with
/// our transcription for an install that has no `L2.eng`. `CLAUDE.md` rule 6:
pub(crate) fn far_box_text(ctx: &Ctx, index: usize) -> String {
    let s = ctx.assets.shell.text(FAR_BOX_YEAR_GROUP, index);
    if !s.is_empty() {
        return s.to_string();
    }
    match index {
        FAR_BOX_YEAR_LABEL => "Year".to_string(),
        _ => "Click on the county you wish to view.".to_string(),
    }
}



impl MapScreen {
    pub(super) fn draw_far_box(&self, ctx: &Ctx, canvas: &mut Canvas, debug: bool) {
        let ink = &ctx.assets.ink;
        // **`Screen_DrawCampaign`'s far-zoom arm** (`0x0040F5FD`), whole:
        //
        // ```c
        // Ui_DrawBox(0, 0x19C, 0x1E, 4);            /* (0, 412), 480 x 64   */
        // DAT_0058FE2C = 1;
        // g_penAdvance = 0;
        // Eng_DrawString(0x65, g_scenarioIndex, 0x40, 0x1A8, &g_fontHeading, 0x3F);
        // Eng_DrawString(0x22, 0, g_penAdvance + 0x50, 0x1A8, &g_fontHeading, 0x3F);
        // Ui_DrawYear(g_year, g_penAdvance + 0x60, 0x1A8, 1);
        // DAT_0058FE2C = 0;
        // Eng_DrawString(0x22, 1, 0x50, 0x1C6, &g_fontBody, 0x3F);
        // ```
        //
        // The box was here
        // status line out of it and left the box **empty**, which is the hole
// that correction filed. Group 101 is the sixty map
        // names and group 34 is *"Year"* and *"Click on the county you wish to
        // view."* — the game saying in its own words what the far zoom is for,
// so `Map_Click` does nothing at zoom 2. `docs/draws-map.md`
        // §5.4, C89, C189.
        //
        // §7 both say *"the map's name, the season
        // draws three things
        // the menu bar, out of group 29.
        //
        // `g_penAdvance` is the width drawn **since the reset**, cumulative
        // over both strings, and every `Pen` method returns an absolute x — so
        // `g_penAdvance + 0x50` after a name drawn at `0x40` is sixteen pixels
        // past where that name ended, and `g_penAdvance + 0x60` after a label
        // drawn at `0x50` is sixteen past *that*. Written as the subtraction
        // the decompilation implies, like `draw_menu_bar` two hundred lines
        // below. `docs/decisions.md` C61 — the same confusion, seven times.
        if self.zoom.id == FAR.id {
            // C282: the box and its first words from the frame's left edge, in whole cells.
            let dx = -((-self.left() + 15) / 16 * 16);
            match &ctx.assets.chrome {
                Some(c) => c.draw_box(canvas, dx, 412, 30 - dx / 16, 4, 0),
                None => widget::panel(canvas, ink, Rect::new(dx, 412, 480 - dx, 64)),
            }
            let pen = crate::shell::Pen {
                assets: &ctx.assets.shell,
                ink,
                chrome: ctx.assets.chrome.as_ref(),
                shadow: Some(font::SHADOW),
                caps: None,
            };
            // `DAT_0058FE2C = 1` over the three heading draws.
            let caps = pen.drop_caps();
            let face = crate::shell::Face::Heading;
            let name = map_name(ctx);
            let after_name = caps.text_in(face, canvas, dx + FAR_BOX_NAME_X, FAR_BOX_Y, &name, font::TEXT);
            let after_year_label = caps.text_in(
                face,
                canvas,
                after_name - (dx + FAR_BOX_NAME_X) + dx + FAR_BOX_YEAR_LABEL_X,
                FAR_BOX_Y,
                &far_box_text(ctx, FAR_BOX_YEAR_LABEL),
                font::TEXT,
            );
            caps.year(
                canvas,
                after_year_label - FAR_BOX_YEAR_LABEL_X + FAR_BOX_YEAR_X,
                FAR_BOX_Y,
                ctx.game.kingdom.year,
                1,
                font::TEXT,
            );
            // `DAT_0058FE2C = 0` again.
            pen.body(
                canvas,
                dx + FAR_BOX_ADVICE_X,
                FAR_BOX_ADVICE_Y,
                &far_box_text(ctx, FAR_BOX_ADVICE),
                font::TEXT,
            );
            if debug {
                text::draw(canvas, 24, FAR_BOX_ADVICE_Y + 14, &self.status, ink.text);
            }
        }
    }
}
