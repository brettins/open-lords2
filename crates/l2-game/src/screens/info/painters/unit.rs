use super::*;
use l2_view::Canvas;
use crate::input::Rect;
use crate::screen::Ctx;
use crate::shell::{font, noun, Face, Pen};

/// `UnitPanel_Draw` (`0x0041B19D`) [V].
pub(crate) fn draw_unit(ctx: &Ctx, pen: &Pen, canvas: &mut Canvas, l: Layout, id: usize) {
    let a = pen.assets;
    let icon = |frame: usize, canvas: &mut Canvas| {
        if let Some(f) = a.sheet(ICON_SHEET).and_then(|s| s.frame(frame)) {
            canvas.blit(&f, ICON_AT.0, l.y(ICON_AT.1));
        }
    };
    let k = &ctx.game.kingdom;
    let Some(u) = k.campaign.units.get(id) else { return };
    l2_net::trace!("call", 0x0041B19D, "UnitPanel_Draw", unit = id as i64);
    use l2_kingdom::unit::UnitKind;
    let (heading, body, frame) = match u.kind {
        UnitKind::Merchant => MERCHANT,
        UnitKind::PeasantMob => PEASANTS,
        UnitKind::Transport => TRANSPORT,
        _ if u.owner == ctx.game.player => OWN_ARMY,
        _ => ENEMY_ARMY,
    };
    // UnitPanel_Draw 0x0041B19D, after Ui_OkButton: kinds 3 and 2
    // `Ui_DrawInsetRect(0x20, R*0x10+0x38, 400, (0x18-R)*0x10)`, kind 4
    // `Ui_DrawInsetRect(0x20, R*0x10+0x50, 400, (0x16-R)*0x10)`. [V]
    match u.kind {
        UnitKind::Merchant | UnitKind::PeasantMob => {
            pen.inset(canvas, Rect::new(0x20, l.y(0x38), 400, (0x18 - l.row) * 16));
        }
        UnitKind::Transport => {
            pen.inset(canvas, Rect::new(0x20, l.y(0x50), 400, (0x16 - l.row) * 16));
        }
        _ => {}
    }
    icon(frame, canvas);
    // ```c
    // if (local_20 == 2) {                                /* transport */
    //   g_penAdvance = 0;
    //   Eng_DrawString(0x1f, 2, 0x18, R * 0x10 + 0x30, &g_fontHeading, 0x3f);
    //   Eng_DrawString(100, unit[+0x167] + g_scenarioIndex * 0x14,
    //                  g_penAdvance + 0x18, R * 0x10 + 0x30, &g_fontHeading, 0x3f);
    // } else if (local_20 != 6) {                         /* merchant, peasants */
    //   Eng_DrawString(0x1f, local_20, 0x28, R * 0x10 + 0x40, &g_fontHeading, 0x3f);
    // }
    // ...                                                 /* kind == 1 */
    // g_penAdvance = 0;
    // Eng_DrawString((char)unit.owner + 0x5d, unit.nameIndex, 0x28,
    //                R * 0x10 + 0x30, &g_fontHeading, 0x3f);
    // ```
    //
    // `+0x167` on a transport is [`l2_kingdom::unit::Unit::cargo_county`].
    match u.kind {
        UnitKind::Transport => {
            let y = l.y(TRANSPORT_HEADING_AT.1);
            let w = pen.eng_in(
                Face::Heading,
                canvas,
                UNIT_GROUP,
                heading,
                TRANSPORT_HEADING_AT.0,
                y,
                font::TEXT,
            );
            let name = super::super::super::county::county_name(ctx, u.cargo_county);
            pen.heading(canvas, w, y, &name, font::TEXT);
        }
        UnitKind::Army => {
            pen.eng_in(
                Face::Heading,
                canvas,
                ARMY_NAME_GROUP + u.owner as usize,
                u.name_index as usize,
                HEADING_X,
                l.y(ARMY_NAME_DY),
                font::TEXT,
            );
        }
        _ => {
            pen.eng_in(
                Face::Heading,
                canvas,
                UNIT_GROUP,
                heading,
                HEADING_X,
                l.y(HEADING_DY),
                font::TEXT,
            );
        }
    }
    if u.kind == UnitKind::Army {
        // `docs/decisions.md` C110.
        let w = pen.eng(canvas, UNIT_GROUP, ARMY_FROM, HEADING_X, l.y(0x4A), font::TEXT);
        let name = super::super::super::county::county_name(ctx, u.home_county);
        pen.body(canvas, w, l.y(0x4A), &name, font::TEXT);
    }
    if u.kind != UnitKind::Army {
        let s = a.text(UNIT_GROUP, body).to_string();
        pen.body_wrapped(canvas, BODY_X, l.y(BODY_DY), BODY_WRAP, &s, font::TEXT);
    } else {
        // **The army's body line is the fourth thing `g_optArmiesEat`
        // gates** — `UnitPanel_Draw` (`0x0041B19D`), the `kind == 1`
        // arm. With foraging off it is one line at `+0x70`; with it
        // on the body moves up to `+0x5E` and two more follow:
        //
        // ```c
        // if (g_optArmiesEat == 1) {
        //   FUN_0040328E(0x1f, local_1c,  0x68, R*0x10+0x5e, 0x120, …, 0x3f);
        //   FUN_0040328E(0x1f, local_18,  0x68, R*0x10+0x72, 0x120, …, 0x3f);
        //   local_8 = unit.starvation == 0 ? 0x3f : 0xf9;
        //   FUN_0040328E(0x1f, unit.starvation + 0x1b, 0x68, R*0x10+0x86, 0x140, …, local_8);
        // } else FUN_0040328E(0x1f, local_1c, 0x68, R*0x10+0x70, 0x120, …, 0x3f);
        // ```
        //
        // `local_18` is 31/23…26 by the two owners — the supply
        // state `docs/armies.md` §3.4 tabulates, and 31/26 is
        // unreachable here because an enemy army in your county
        // takes 24. The starvation line is 31/27…31 off `+0x155`,
        // red once the counter leaves zero.
        let armies_eat = k.options.armies_eat;
        let s = a.text(UNIT_GROUP, body).to_string();
        let dy = if armies_eat { 0x5E } else { 0x70 };
        pen.body_wrapped(canvas, BODY_X, l.y(dy), BODY_WRAP, &s, font::TEXT);
        if armies_eat {
            let county_owner =
                k.counties.get(u.county as usize).map_or(0, |c| c.owner as i32);
            let supply = if u.owner == ctx.game.player {
                if county_owner == ctx.game.player as i32 { SUPPLY0 } else { SUPPLY0 + 1 }
            } else if county_owner == u.owner as i32 {
                SUPPLY0 + 2
            } else {
                SUPPLY0 + 1
            };
            // B349 fixed, [D] ours, C429: no `L2.eng` string says it, and `UnitPanel_Draw` (`0x0041B19D`) never reads the county's food [V].
            let short = ctx.game.presentation_quirks.army_panel_says_when_food_is_short
                && u.owner == ctx.game.player
                && !l2_kingdom::unit::county_feeds(&k.tables, &k.counties, u);
            let (s, colour) = if short {
                (FOOD_SHORT.to_string(), STARVING)
            } else {
                (a.text(UNIT_GROUP, supply).to_string(), font::TEXT)
            };
            pen.body_wrapped(canvas, BODY_X, l.y(0x72), BODY_WRAP, &s, colour);
            let band = (u.starvation.clamp(0, 4)) as usize;
            let colour = if band == 0 { font::TEXT } else { STARVING };
            let s = a.text(UNIT_GROUP, HEALTH0 + band).to_string();
            pen.body_wrapped(canvas, BODY_X, l.y(0x86), 0x140, &s, colour);
        }
    }
    if u.kind == UnitKind::Merchant {
        // UnitPanel_Draw 0x0041B19D: `Eng_DrawString(5, unit.nameIndex, 0x68, R * 0x10 + 0xA4,
        // &g_fontBody, 0x3F)` — the merchant's own name, and group
        // 5's only consumer here.
        pen.eng(canvas, MERCHANT_NAME_GROUP, u.name_index as usize, 0x68, l.y(0xA4), font::TEXT);
    }
    if u.kind == UnitKind::Transport {
        // UnitPanel_Draw 0x0041B19D: `Pl8_DrawFrame(g_miscCtySheet, realm.shieldIndex + 0x55,
        // 0x198, R * 0x10 + 0x60)` — whose supplies these are.
        let shield = k.realms.get(u.owner as usize).map_or(0, |r| r.shield_index);
        pen.misc_frame(canvas, shield as usize + 0x55, 0x198, l.y(0x60));
        // `troops[0]` is grain and `troops[2]` cattle — group 8
        // nouns `0x44` and `0x46`, and the two `Misc_cty` icons.
        pen.misc_frame(canvas, 0x21, 0x38, l.y(0xA0));
        pen.count(canvas, 0x60, l.y(0xA4), u.troops[0], noun::GRAIN, font::TEXT);
        pen.misc_frame(canvas, 0x26, 0x104, l.y(0xA0));
        pen.count(canvas, 0x12E, l.y(0xA4), u.troops[2], noun::COW, font::TEXT);
    }
    if u.kind == UnitKind::Army && u.owner == ctx.game.player {
        // UnitPanel_Draw 0x0041B19D: `Ui_DrawInsetRect(0x18, (R + 8) * 0x10 + 0x18, 0x1A0,
        // (0xE - R) * 0x10)` — the recess the troop grid sits in,
        // drawn before the lines on it.
        pen.inset(canvas, Rect::new(0x18, (l.row + 8) * 16 + 0x18, 0x1A0, (0xE - l.row) * 16));
        let w = pen.eng(canvas, UNIT_GROUP, FORMED, HEADING_X, l.y(0xA0), font::TEXT);
        // `Ui_DrawYear(yearFormed, g_penAdvance + 0x28, …, 0)` —
        // **style 0, which appends `L2.eng` 26/1 "AD"**. Rule 6.
        pen.year(canvas, w, l.y(0xA0), u.year_formed, 0, font::TEXT);
        let w = pen.eng(canvas, UNIT_GROUP, WAGES, 0xF8, l.y(0xA0), font::TEXT);
        pen.count(canvas, w, l.y(0xA0), u.wages, noun::CROWN, font::TEXT);
        if u.garrison_county() == 0 {
            let left = (MOVE_ALLOWANCE - u.moves_used as i32).max(0);
            // `Ui_DrawNumber(left, '@', &DAT_004D4228, 0xF8, …, body)`, and
            // `DAT_004D4228` is a NUL: the lead holds a column and there is
            // no suffix. The old `number(…, true)` dropped the one and
            // invented the other, so the digit sat four pixels left and
            // *"moves left"* landed where it should by coincidence. **[V]**
            let face = crate::shell::Face::Body;
            let w = pen.number_in(face, canvas, 0xF8, l.y(0x170), left, '@', "", font::TEXT);
            pen.eng(canvas, UNIT_GROUP, MOVES_LEFT, w, l.y(0x170), font::TEXT);
        }
        // UnitPanel_Draw 0x0041B19D: `Sprite_WGenSprite(0x28, DAT_004DC560, DAT_004DC562 +
        // DAT_00553D2C * 0x10)` — the widget record's `(48, 352)`
        // **plus the row**, which the `- l.row * 16` here cancelled.
        let first = if u.garrison_county() == 0 { icon::MOVE } else { icon::SORTIE };
        for (i, &frame) in [first, icon::DISBAND, icon::SPLIT].iter().enumerate() {
            if let Some(f) = a.sheet(ICON_SHEET).and_then(|s| s.frame(frame)) {
                canvas.blit(&f, BUTTON_X[i], l.y(BUTTON_DY));
            }
        }
        // `FUN_004224E7(unit, 0, 0x38, R * 0x10 + 0xBE, &g_fontBody, 2)`,
        // whose mode-2 loop is `for (c = 0; c < 6; c += 2)` at
        // `c * 0xD + y` — **the step is two troops, so a row of the
        // pair is `0x1A` apart, not `0xD`.** Ours halved it and the
        // seven rows piled into four.
        for t in 0..7usize {
            let row = (t / 2) as i32 * 0x1A;
            let (cx, nx) = if t % 2 == 0 { (0x38, 0x58) } else { (0xF8, 0x118) };
            pen.misc_frame(canvas, 0x2F + t, cx, l.y(0xBE + row));
            // `Ui_DrawCount(troops[t], t * 2 + 0x34, …, body)`.
            pen.count(
                canvas,
                nx,
                l.y(0xC2 + row),
                u.troops[t],
                noun::TROOP + t * 2,
                font::TEXT,
            );
        }
        // The loop's last statement, after `c` has left it at 6:
        // `Ui_DrawCount(menTotal, 0x48, x + 0xE0, 6 * 0xD + y + 4)`.
        pen.count(canvas, 0x118, l.y(0xC2 + 3 * 0x1A), u.men, noun::TOTAL_MEN, font::TEXT);
        // ```c
        // if (unit.mercMen == 0) {
        //   Eng_DrawString(0x10, 0, 0x38, R * 0x10 + 0x130, &g_fontHeading, 0x3f);
        // } else {
        //   g_penAdvance = 0;
        //   Ui_DrawNumber(mercMen, '@', &DAT_004d422c, 0x38, R * 0x10 + 0x130, &g_fontHeading, 0x3f);
        //   Eng_DrawString(0x10, mercBand, g_penAdvance + 0x38, …, &g_fontHeading, 0x3f);
        //   Ui_DrawUnitNoun(mercMen, mercTroop * 2 + 0x34, g_penAdvance + 0x38, …);
        // }
        // ```
        //
        // `Ui_DrawUnitNoun` (`0x0041AC3E`) is `value == 1 ? index : index + 1`
        // — no `-1` arm, unlike `Ui_DrawCount`, and none is needed for a byte.
        let y = l.y(MERC_LINE_AT.1);
        match u.mercenaries {
            Some(m) if m.men != 0 => {
                let w = pen.number_in(
                    Face::Heading,
                    canvas,
                    MERC_LINE_AT.0,
                    y,
                    m.men(),
                    '@',
                    "",
                    font::TEXT,
                );
                let w = pen.eng_in(
                    Face::Heading,
                    canvas,
                    NATIONALITY_GROUP,
                    m.band as usize,
                    w,
                    y,
                    font::TEXT,
                );
                let index = crate::shell::unit_noun(i32::from(m.men), noun::TROOP + m.troop as usize * 2);
                pen.eng_in(
                    Face::Heading,
                    canvas,
                    crate::shell::COUNT_NOUN_GROUP,
                    index,
                    w,
                    y,
                    font::TEXT,
                );
            }
            _ => {
                pen.eng_in(
                    Face::Heading,
                    canvas,
                    NATIONALITY_GROUP,
                    0,
                    MERC_LINE_AT.0,
                    y,
                    font::TEXT,
                );
            }
        }
    }
}
