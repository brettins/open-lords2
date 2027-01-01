//! `[D]` C472: who fights, on the map of a seat that does not, in the chat's look. No `L2.eng` group has the words.

use super::draw::{GAP, LEFT, MARGIN, SWATCH};
use super::{edged, swatch, Plain, CREAM, ROW};
use crate::screen::Ctx;
use crate::screens::{battle::{battle_in, is_people, ownerless_plain}, county::county_name, message::lord_name};
use crate::shell::Pen;
use crate::text::{shown_name, Metrics};
use l2_formats::Palette;
use l2_view::campaign::TOP_BAR_H;
use l2_view::Canvas;

const TOP: i32 = TOP_BAR_H + MARGIN;

/// `left`: the map's left edge.
pub fn draw_fight(ctx: &Ctx, canvas: &mut Canvas, palette: &Palette, left: i32) {
    let Some((a, d)) = crate::command::others_fight(ctx.game) else { return };
    let Some(county) = ctx.game.battle.as_ref().map(|b| b.county) else { return };
    let (pen, plain) = (Pen::for_screen(ctx).flat(), Plain(&ctx.assets.shell));
    let ink = l2_view::ink::nearest(palette, CREAM);
    edged(ink, |(dx, dy), ink| {
        let (mut x, y) = (left + LEFT + dx, TOP + dy);
        plain.draw(canvas, &pen, (x, y), &battle_in(&county_name(ctx, county)), ink);
        let y = y + ROW;
        for (owner, before) in [(a, ""), (d, " against ")] {
            plain.draw(canvas, &pen, (x, y), before, ink);
            x += plain.width(&before.chars().collect::<Vec<_>>());
            let shield = ctx.game.kingdom.realms.get(usize::from(owner)).map(|r| r.shield_index).filter(|&s| s != 0);
            if let Some(shield) = shield {
                swatch(canvas, &pen, Some(shield), (x, y, SWATCH), ink);
                x += SWATCH + GAP;
            }
            let lord = !is_people(owner);
            let name = if lord { lord_name(ctx, owner) } else { ownerless_plain(ctx) };
            // `L2.eng` 99 is a sentence, "The people."; after "against" its capital goes.
            let name = name.strip_prefix('T').filter(|_| !lord && !before.is_empty()).map_or(name.clone(), |rest| format!("t{rest}"));
            let name = shown_name(&name);
            plain.draw(canvas, &pen, (x, y), name, ink);
            x += plain.width(&name.chars().collect::<Vec<_>>());
        }
    });
}
