use l2_sim::terrain::DIM;
use l2_view::scene::{draw_overview_cell, OverviewCell};
use crate::battlefield::{
    Cursor, LiveBattle,
};

/// **Cell byte `+5`, as `FUN_004BC51A` reads it, already turned into the
/// `t2_spri.pl8` frame it picks.** One byte a cell: the man's owning realm's
/// `shieldIndex`, `6` for the ownerless, `0` —
/// also the value the original's `if (DAT_005C9288 != 0)` guard drops.
///
/// The cell is [`l2_view::scene::drawn_cell`]'s, not `(f.x, f.y)`: byte `+5`
/// moves with `mapX`/`mapY`, and `FUN_00491B1F` moves those at the *start* of a
/// crossing. A man walking east is on the minimap's next cell for the whole of
/// it, as he is in the viewport. **[V]**
pub(crate) fn overview_occupants(game: &crate::Game, live: &LiveBattle) -> Vec<u8> {
    let mut occupants = vec![0u8; l2_sim::terrain::CELLS];
    for i in 0..live.runner.fighters.len() {
        if !live.runner.is_alive(i) {
            continue;
        }
        let f = &live.runner.fighters[i];
        let owner = live.runner.sim.figures[f.sim].owner;
        let colour = if owner == l2_kingdom::levy::OWNERLESS {
            l2_kingdom::levy::OWNERLESS
        } else {
            game.kingdom.realms.get(owner as usize).map_or(0, |r| r.shield_index)
        };
        if colour == 0 {
            continue;
        }
        let ((cx, cy), _) = l2_view::scene::drawn_cell(f);
        if (0..DIM as i32).contains(&cx) && (0..DIM as i32).contains(&cy) {
            occupants[cy as usize * DIM + cx as usize] = colour;
        }
    }
    occupants
}

/// `Battle_LoadAssets` `0x004987B7`'s ladder. [V]
pub(crate) fn ground_of(live: Option<&LiveBattle>) -> l2_view::scene::Ground {
    l2_view::scene::Ground::for_battle(live.filter(|b| b.is_siege()).map(|b| b.runner.stone_castle()))
}

pub(crate) struct FieldPicture<'a> {
    pub(crate) raster: l2_view::Canvas,
    /// The palette `raster` is drawn in.
    pub(crate) palette: &'a l2_formats::Palette,
    /// The dot of `SIDE_B`'s men and of `SIDE_A`'s.
    pub(crate) dots: [u8; 2],
}

/// The whole overview, `Overview_DrawRows` (`0x004BC51A`) [V]. [D] C410: for the save list, without the chequered edge.
pub(crate) fn field_picture<'a>(ctx: &crate::screen::Ctx<'a>, live: &LiveBattle) -> Option<FieldPicture<'a>> {
    let assets: &'a crate::game::Assets = ctx.assets;
    let ground = ground_of(Some(live));
    let sheets = assets.battle.as_ref()?.ground(ground).overview.as_ref()?;
    let mut raster = l2_view::Canvas::new(l2_view::scene::OVERVIEW_SIDE, l2_view::scene::OVERVIEW_SIDE);
    for (i, shield) in overview_occupants(ctx.game, live).into_iter().enumerate() {
        let cell = if shield == 0 { OverviewCell::Ground } else { OverviewCell::Man(shield) };
        draw_overview_cell(&mut raster, &live.runner.field, sheets, (i % DIM, i / DIM), cell);
    }
    let (b, a) = side_shields(ctx.game, live);
    let dot = |shield: u8| sheets.men.frame(shield as usize).and_then(|f| f.indices.first().copied()).unwrap_or(0);
    Some(FieldPicture { raster, palette: assets.shell.palette(ground.palette())?, dots: [dot(b), dot(a)] })
}

/// **A side's shield plate index**, `DAT_00568934` / `DAT_00568938` as
/// `FUN_004A0000`'s seeder writes them:
///
/// ```c
/// DAT_00568934 = g_units[g_battleArmyA + 0x02];   /* the shield byte */
/// if (DAT_00568934 == 0) DAT_00568934 = 6;
/// ```
///
/// The unit byte is a copy of realm `+0x0A`, so ours reads the realm
/// `side_owner` names. The clamp is the original's and it is what keeps an ownerless
/// army off frame 6, which is a button. **[V]**
pub(crate) fn side_shield(game: &crate::Game, live: &LiveBattle, side: l2_sim::Side) -> u8 {
    let shield = raw_shield(game, live, side);
    if shield == 0 { 6 } else { shield }
}

pub(crate) fn raw_shield(game: &crate::Game, live: &LiveBattle, side: l2_sim::Side) -> u8 {
    crate::command::side_owner(game, live, side).and_then(|o| game.kingdom.realms.get(o as usize)).map_or(0, |r| r.shield_index)
}

/// The men's sheets: `FUN_004987B7` (`0x004987B7`) indexes the asset table by the
/// army's unclamped shield byte, `shield * 7 + 0x12 + troop` (00490000.c:3811). [V]
pub(crate) fn side_colours(
    game: &crate::Game,
    live: &LiveBattle,
) -> (l2_view::figures::Colour, l2_view::figures::Colour) {
    let colour = |side| {
        let all = l2_view::figures::Colour::ALL;
        all[(raw_shield(game, live, side) as usize).min(all.len() - 1)]
    };
    (colour(l2_sim::SIDE_B), colour(l2_sim::SIDE_A))
}

pub(crate) fn side_shields(game: &crate::Game, live: &LiveBattle) -> (u8, u8) {
    (side_shield(game, live, l2_sim::SIDE_B), side_shield(game, live, l2_sim::SIDE_A))
}

/// `g_battleMenA` and `g_battleMenB` in the order `FUN_00423530` draws them —
/// the count under the left shield first. `Battle_CountMenByType` (`0x00481B9A`, `00480000.c:713-720`)
/// counts troop types 0 … 6: an engine's crew and an oil pot's are in neither. [V]
pub(crate) fn side_men(live: &LiveBattle) -> (u32, u32) {
    (live.runner.men_of_side(l2_sim::SIDE_B), live.runner.men_of_side(l2_sim::SIDE_A))
}

pub fn cursor_of(live: &LiveBattle) -> Cursor {
    live.cursor()
}



/// `FUN_004B1310` (`004b0000.c:651`) builds its grey table from the live `g_paletteRgb`, which
/// `Screen_DrawBattlefield` (`00420000.c:1040`) sets to the siege's palette or the field's. [V]
pub(crate) fn battle_grey(assets: &crate::Assets, ground: l2_view::scene::Ground) -> [u8; 256] {
    let palette = assets.shell.palette(ground.palette()).unwrap_or(&assets.palette);
    l2_view::canvas::shade_table(palette)
}
