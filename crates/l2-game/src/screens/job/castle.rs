use super::*;
use l2_kingdom::siege::CASTLE_DEGRADED_DAMAGED;
use l2_kingdom::Kingdom;
use l2_kingdom::tables::{
    Tables, JOB_CASTLE_BUILDING,
};
use l2_view::Canvas;
use crate::screen::Ctx;
use crate::shell::{noun, Face, Pen};

/// **`Castle_DrawStatusBlock(county, x, y, row)` (`0x0041DEDB`)**, 13 call
/// sites, at a caller-chosen origin. The job popup passes `(-0x20, 0x40, 0)`,
/// so its column is `x + 0x60 = 0x40` and its first line `y + 0x68 = 0xA8`.
///
/// ```text
/// 71/0x10 at (x+0x60, r+0x68) + Ui_DrawNumber(DAT_004D8A24[type], ' ', " %", pen + x+0x60)
/// 71/0xB  at (x+0x60, r+0x78) + Ui_DrawNumber(DAT_004D8A0C[type], ' ', " ",  pen + x+0x60) + 71/0xC
/// Ui_DrawCount(+0x1D0, 0xE,  x+0x60, r+0x90) + 71/6
/// Ui_DrawCount(+0x1D4, 0x10, x+0x60, r+0xA0) + 71/7
/// +0x1A6 == 0 ? 71/0x11 at (x+0x60, r+0xB0)
///             : Ui_DrawCount(labour[3], 0x26, x+0x60, r+0xB0) + 71/8 + Ui_DrawCount(+0x1A6, 0x42, pen + x+0x60)
/// ```
///
/// where `r = row * 0x10 + y`. `+0x1A6` is `Castle_BuildEstimate`'s byte, which
/// [`l2_kingdom::industry::castle_seasons_left`] recomputes (C164); the byte's
/// width is kept, so an estimate past 255 wraps as the original's store does.
#[allow(clippy::too_many_arguments)]
pub fn castle_status_block(
    pen: &Pen,
    ctx: &Ctx,
    canvas: &mut Canvas,
    id: usize,
    x: i32,
    y: i32,
    row: i32,
) {
    let k = &ctx.game.kingdom;
    let (t, Some(c)) = (&k.tables, k.counties.get(id)) else { return };
    let left = x + 0x60;
    let top = row * 0x10 + y;

    let at = say(pen, ctx, canvas, CASTLE_GROUP, 0x10, left, top + 0x68);
    let bonus = castle_word(t, CASTLE_TAX_BONUS_BASE + usize::from(c.castle_type));
    pen.number_in(Face::Body, canvas, at, top + 0x68, bonus, ' ', " %", BODY_INK);

    let at = say(pen, ctx, canvas, CASTLE_GROUP, 0x0B, left, top + 0x78);
    let barracks = castle_barracks(ctx, c.castle_type);
    let at = pen.number_in(Face::Body, canvas, at, top + 0x78, barracks, ' ', " ", BODY_INK);
    say(pen, ctx, canvas, CASTLE_GROUP, 0x0C, at, top + 0x78);

    // B354 fixed, [D] ours, C440: `L2.eng` 71 has no words for a bill the store covers.
    let paid = says_paid_at_season_end(ctx, id);
    for (owed, noun, index, ours, y) in [
        (c.castle_stone_owed, noun::STONE, 6, STONE_PAID, top + 0x90),
        (c.castle_wood_owed, noun::WOOD, 7, WOOD_PAID, top + 0xA0),
    ] {
        let at = count(pen, ctx, canvas, owed, noun, left, y);
        if paid && owed > 0 {
            pen.body(canvas, at, y, ours, BODY_INK);
        } else {
            say(pen, ctx, canvas, CASTLE_GROUP, index, at, y);
        }
    }
    // [D] C450: with no builders to come the original's line stands. `+0x1C3` is 2 after `Siege_RecordCastleDamage` (`0x004784CA`), 1 after `Castle_Order` (`0x00436D02`) [V].
    // C480: builders already there work at this season's end [V], so 71/8 counts them.
    let builders = c.labour[JOB_CASTLE_BUILDING];
    if paid && builders == 0 && l2_kingdom::industry::paid_castle_gets_builders(t, c) {
        let starts = if c.castle_degraded == CASTLE_DEGRADED_DAMAGED { REPAIRS_NEXT } else { BUILDING_NEXT };
        pen.body(canvas, left, top + 0xB0, starts, BODY_INK);
        return;
    }

    let seasons = if paid && builders > 0 {
        l2_kingdom::industry::paid_castle_seasons(t, c)
    } else {
        l2_kingdom::industry::castle_seasons_left(t, c)
    } as u8;
    if seasons == 0 {
        say(pen, ctx, canvas, CASTLE_GROUP, 0x11, left, top + 0xB0);
    } else {
        let at = count(pen, ctx, canvas, builders, noun::BUILDER, left, top + 0xB0);
        let at = say(pen, ctx, canvas, CASTLE_GROUP, 8, at, top + 0xB0);
        count(pen, ctx, canvas, i32::from(seasons), noun::SEASON, at, top + 0xB0);
    }
}

/// [D] ours, B354, C440: in place of 71/6, *"of stone needed,"*.
pub const STONE_PAID: &str = "of stone due at season end,";
/// [D] ours, B354, C440: in place of 71/7, *"of wood needed."*
pub const WOOD_PAID: &str = "of wood due at season end.";
/// [D] ours, B354, C450: in place of the 71/8 line, which counts 100 seasons.
pub const REPAIRS_NEXT: &str = "Repairs start next season.";
/// [D] ours, B354, C450: the same, for a new castle or an upgrade.
pub const BUILDING_NEXT: &str = "Building starts next season.";

/// B354, C440, C480: the switch, and [`paid_at_season_end`]. The county strip's castle cell (`0x004107D1`) too.
pub(crate) fn says_paid_at_season_end(ctx: &Ctx, id: usize) -> bool {
    ctx.game.presentation_quirks.castle_panel_says_when_it_is_paid && paid_at_season_end(&ctx.game.kingdom, id)
}

/// B354: some of the bill (`+0x1D0`, `+0x1D4`) is still owed, and the store covers it. `Castle_BuildEstimate`
/// (`0x00450E46`) lets no builders on until then [V].
fn paid_at_season_end(k: &Kingdom, id: usize) -> bool {
    let c = &k.counties[id];
    c.castle_degraded != 0
        && (c.castle_wood_owed, c.castle_stone_owed) != (0, 0)
        && k.realms.get(usize::from(c.owner)).is_some_and(|r| {
            l2_kingdom::industry::castle_bill_in_store(&k.tables, &k.counties[..=k.county_count], r, id)
        })
}

/// **The castle tables as the original addresses them: one run of 28 words
/// from `0x004D89E8`.** `CASTLE_WORKFORCE` is ten of them (to `0x004D8A10`),
/// then `g_castleGarrisonCap` six, the tax bonuses six (`0x004D8A28`) and the
/// free archers six (`0x004D8A40`).
///
/// `Castle_DrawStatusBlock` indexes two of them by `castleType` from a base one
/// word low — `&DAT_004D8A0C + type * 4` and `&DAT_004D8A24 + type * 4` — which
/// is right for types 1…5 and **reads the neighbouring table at type 0**: the
/// barracks line then says `CASTLE_WORKFORCE[4].1`, **2500**, and the tax line
/// the garrison table's trailing zero. Both words read out of the shipped exe
/// at those addresses (`c4 09 00 00`, `00 00 00 00`). `[V]` on the bytes; that a
/// player building a first castle sees *"Barracks for 2500 troops."* is `[I]`
/// — the reading of the painter, not observed.
pub(crate) fn castle_word(t: &Tables, index: usize) -> i32 {
    let c = &t.castle;
    let mut run = [0i32; 28];
    for (i, &(a, b)) in c.workforce.iter().enumerate() {
        run[i * 2] = a;
        run[i * 2 + 1] = b;
    }
    run[10..16].copy_from_slice(&c.garrison_cap);
    run[16..22].copy_from_slice(&c.tax_bonus_pct);
    run[22..28].copy_from_slice(&c.free_archers);
    run.get(index).copied().unwrap_or(0)
}

/// `&DAT_004D8A0C`, as a word of [`castle_word`]'s run.
pub(crate) const CASTLE_BARRACKS_BASE: usize = (0x004D_8A0C - 0x004D_89E8) / 4;
/// `&DAT_004D8A24`, the same.
pub(crate) const CASTLE_TAX_BONUS_BASE: usize = (0x004D_8A24 - 0x004D_89E8) / 4;

/// Castle_DrawStatusBlock 0x0041DEDB's barracks word; B105 fixed, 0 for no castle.
pub(in crate::screens) fn castle_barracks(ctx: &Ctx, castle_type: u8) -> i32 {
    if castle_type == 0 && ctx.game.presentation_quirks.no_castle_no_barracks {
        return 0;
    }
    castle_word(&ctx.game.kingdom.tables, CASTLE_BARRACKS_BASE + usize::from(castle_type))
}
