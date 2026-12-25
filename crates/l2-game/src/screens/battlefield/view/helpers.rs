#![allow(unused_imports)]
use super::*;
use super::screen::*;
use super::drawing::*;
use super::*;
use l2_sim::runner::Formation;
use l2_sim::terrain::DIM;
use l2_view::{text, Canvas};
use crate::battlefield::{
    self, BannerLayout, Button, Cursor, LiveBattle, Mode, OVERVIEW, TILE, VIEW, VIEW_COLS,
    VIEW_ROWS,
};
use crate::input::{Event, Key, Rect};
use crate::press::{Press, Widget};
use crate::screen::{Ctx, Screen, ScreenId, Transition};
use crate::screens::menubar;
use crate::shell::{font, Pen};
use crate::turn::{self, TurnStep};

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

/// **A side's shield plate index**, `DAT_00568934` / `DAT_00568938` as
/// `FUN_004A0000`'s seeder writes them:
///
/// ```c
/// DAT_00568934 = g_units[g_battleArmyA + 0x02];   /* the shield byte */
/// if (DAT_00568934 == 0) DAT_00568934 = 6;
/// ```
///
/// The unit byte is a copy of realm `+0x0A`, so ours reads the realm the side's
/// men belong to. The clamp is the original's and it is what keeps an ownerless
/// army off frame 6, which is a button. **[V]**
pub(crate) fn side_shield(game: &crate::Game, live: &LiveBattle, side: l2_sim::Side) -> u8 {
    let shield = raw_shield(game, live, side);
    if shield == 0 { 6 } else { shield }
}

pub(crate) fn raw_shield(game: &crate::Game, live: &LiveBattle, side: l2_sim::Side) -> u8 {
    let owner = live
        .runner
        .fighters
        .iter()
        .enumerate()
        .find(|(i, f)| f.side == side && live.runner.is_alive(*i))
        .or_else(|| live.runner.fighters.iter().enumerate().find(|(_, f)| f.side == side))
        .map(|(_, f)| live.runner.sim.figures[f.sim].owner);
    owner.and_then(|o| game.kingdom.realms.get(o as usize)).map_or(0, |r| r.shield_index)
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
/// the count under the left shield first. `BattleRunner::men` is
/// `Battle_CountMenByType`'s census, troop types 0 … 6.
pub(crate) fn side_men(live: &LiveBattle) -> (u32, u32) {
    (live.runner.men(l2_sim::SIDE_B), live.runner.men(l2_sim::SIDE_A))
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
