//! `[D]` C476, ours: the button that opens a battle other seats fight, and the one back to the map. The original takes
//! every seat to the field (`NetCmd_ReadStartBattle`, `0x00444A9B`) and has neither [V]. No `L2.eng` group has the words.

use super::super::*;
use crate::command::others_fight;
use crate::game::Game;
use crate::input::{Event, Rect};
use crate::screens::battle::{is_people, medallion, ownerless_plain, MEDALLION_SHEET};
use crate::screens::{county::county_name, message::lord_name};
use crate::shell::bevel_rect;
use crate::text::shown_name;
use l2_view::{campaign::PANEL_X, canvas::HEIGHT, scene, Canvas};

/// `Icon_tmp.pl8`: the road of `TileInfo_Draw` (`0x0041C208`), on the button back to the map.
pub const ROAD: usize = 24;
/// From the picture to the side panel and the map's foot: 8 pixels clear of its 1-pixel bevel.
const GAP: i32 = 9;
/// From the picture to its words.
const LIFT: i32 = 6;
/// `ToolTip_Draw`'s, its text from the plate's corner.
const PAD: i32 = 4;
/// The words' widest row: two of the longest names fit the map of a 640 frame.
const WORDS_W: i32 = 400;

impl Machine {
    /// The button's picture in frame columns, and whether it goes to the field.
    pub fn watch_button(&self, game: &Game, frame_w: i32) -> Option<(Rect, bool)> {
        others_fight(game)?;
        let base = self.base();
        let left = *self.placed(frame_w).origins.get(base)?;
        let (watch, size, panel, foot) = match self.stack.get(base)?.id() {
            ScreenId::Campaign => (true, 80, PANEL_X, HEIGHT as i32),
            // The field's last row ends here with the view at its south edge, 8 lower elsewhere (C305); the button stays put.
            ScreenId::Battlefield => (false, 48, scene::FIELD_RIGHT, scene::FIELD_CLIP.y1),
            _ => return None,
        };
        Some((Rect::new(left + panel - GAP - size, foot - GAP - size, size, size), watch))
    }

    fn on_watch(&self, (x, y): (i32, i32), game: &Game, frame_w: i32) -> Option<bool> {
        let open = self.base() + 1 == self.stack.len();
        self.watch_button(game, frame_w).filter(|(r, _)| open && r.contains(x, y)).map(|b| b.1)
    }

    // arm: ours/watch-a-battle left-press
    /// A second quick press is the same one, or it would open the field and leave it.
    pub(super) fn watch_press(&mut self, event: Event, ctx: &mut Ctx) -> bool {
        let (Event::Click { x, y } | Event::DoubleClick { x, y }) = event else { return false };
        let Some(watch) = self.on_watch((x, y), ctx.game, ctx.assets.frame_w) else { return false };
        (self.pointer, self.pointer_in) = ((x, y), true);
        if matches!(event, Event::DoubleClick { .. }) {
            return true;
        }
        if watch {
            self.push(ScreenId::Battlefield);
            if let Some(b) = ctx.game.battle.as_deref_mut() {
                b.look_at_the_fighting();
            }
        } else {
            self.apply(Transition::Pop);
        }
        self.clicks = self.clicks.wrapping_add(1);
        self.dirty = true;
        true
    }

    pub(super) fn watch_frame(&mut self, ctx: &Ctx) {
        let w = ctx.assets.frame_w;
        let now = self.watch_button(ctx.game, w).map(|_| self.pointer_in && self.on_watch(self.pointer, ctx.game, w).is_some());
        self.dirty |= std::mem::replace(&mut self.watch_seen, now) != now;
    }

    pub(super) fn draw_watch(&self, ctx: &Ctx, canvas: &mut Canvas) {
        let w = canvas.width as i32;
        let Some((r, watch)) = self.watch_button(ctx.game, w) else { return };
        let Some(live) = ctx.game.battle.as_deref() else { return };
        (canvas.origin, canvas.origin_y) = (0, 0);
        bevel_rect(canvas, r.x - 1, r.y - 1, r.w + 2, r.h + 2);
        let icon = if watch { medallion(live.is_siege()) } else { ROAD };
        if let Some(f) = ctx.assets.shell.sheet(MEDALLION_SHEET).and_then(|s| s.frame(icon)) {
            let mut f = (*f).clone();
            if !watch {
                // The sheet is in the map's colours.
                let field = self.set_palette(ctx.assets);
                let mut near = [None; 256];
                for p in f.indices.iter_mut().filter(|p| **p != 0) {
                    let to = near[usize::from(*p)].get_or_insert_with(|| l2_view::ink::nearest(&field, ctx.assets.palette.rgb(*p)));
                    *p = *to;
                }
            }
            canvas.blit(&f, r.x, r.y);
        }
        if self.pointer_in && self.on_watch(self.pointer, ctx.game, w).is_some() {
            words(ctx, canvas, r, &if watch { who(ctx, live.county) } else { vec!["Back to the map.".into()] });
        }
    }
}

/// In `ToolTip_Draw`'s (`0x00476E95`) plate.
fn words(ctx: &Ctx, canvas: &mut Canvas, over: Rect, said: &[String]) {
    let pen = crate::tooltip::pen(ctx);
    let wide = |c| ctx.assets.shell.glyph_width(c);
    let rows: Vec<String> = said.iter().flat_map(|s| crate::message::break_lines(s, WORDS_W, wide)).collect();
    // Not `box_size`: its widths are for rows of 180 pixels, its heights for two.
    let (w, h) = (crate::tooltip::widest(&pen, &rows) + 2 * PAD, crate::tooltip::LINE * rows.len() as i32 + PAD + 2);
    let r = Rect::new(over.x + over.w - w, over.y - LIFT - h, w, h);
    crate::tooltip::plate(canvas, r, 1);
    crate::tooltip::write(canvas, &pen, (r.x + PAD, r.y + PAD), &rows);
}

fn who(ctx: &Ctx, county: u8) -> Vec<String> {
    let Some((a, d)) = others_fight(ctx.game) else { return Vec::new() };
    let side = |owner| if is_people(owner) { ownerless_plain(ctx) } else { shown_name(&lord_name(ctx, owner)).to_string() };
    let (a, mut foe) = (side(a), side(d));
    // `L2.eng` 7 and 99, "The Knight" and "The people."; a seat's own name keeps its capital.
    let typed = ctx.game.has_seat(d);
    if let Some(rest) = foe.strip_prefix("The ").filter(|_| !typed) {
        foe = format!("the {rest}");
    }
    vec![format!("Watch the battle in {}.", county_name(ctx, county)), format!("{a} against {foe}.")]
}
