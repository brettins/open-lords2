#![allow(unused_imports)]
use super::*;

use l2_formats::Palette;
use l2_sim::runner::{BattleRunner, Fighter};
use l2_sim::terrain::{Battlefield, DIM};
use l2_sim::{Troop, SIDE_A};
use crate::canvas::{Canvas, Clip};
use crate::engines;
use crate::figures::{self, Anim, Colour};
use crate::missiles;
use crate::sheet::Sheet;

/// Paint the terrain viewport — `Battlefield_Draw32` (`0x004BCBDC`).
pub fn draw_terrain(
    canvas: &mut Canvas,
    field: &Battlefield,
    tiles: &Sheet,
    two: Option<&Sheet>,
    cam: Camera,
) {
    let w = cam.wide;
    // #213, C305 `[D]` ours: the part-row under the whole ones, cut at the clip's last line.
    for row in w.first_row()..=w.last_drawn_row() {
        for col in w.first()..=w.last() {
            let (mx, my) = (cam.x as i32 + col, cam.y as i32 + row);
            if mx < 0 || mx >= DIM as i32 || my < 0 || my >= DIM as i32 {
                continue;
            }
            let cell = field.at(mx as usize, my as usize);
            let (x, y) = (w.x(col), w.y(row));
            let sheet = match cell.tileset() {
                0 => Some(tiles),
                _ => two,
            };
            if let Some(frame) = sheet.and_then(|s| s.frame(cell.gfx as usize)) {
                if row > w.last_row() || x + TILE > w.right {
                    canvas.blit_opaque_clipped(&frame, x, y, w.clip());
                } else {
                    canvas.blit_opaque(&frame, x, y);
                }
            }
            if cell.terrain != 0 && OVERLAY_ELEVATIONS.contains(&cell.elevation) {
                let idx = match cell.terrain {
                    t if t < 0x10 => OVERLAY_BASE + t as usize,
                    _ => OVERLAY_CAP,
                };
                if let Some(frame) = two.and_then(|s| s.frame(idx)) {
                    canvas.blit_clipped(&frame, x, y, w.clip());
                }
            }
        }
    }
}

/// **The cell a figure is drawn from, and the original's `walking` counter
/// for it** — figure `+0x32`, the column of `g_walkOffset32`.
///
/// `BattleMan_Step` (`0x0048F1DD`) takes a step in this order:
///
/// ```c
/// local_10 = BattleMan_TryStepDir(dir);          /* Cell_TryEnter: 1 = free */
/// if (local_10 == 1) {
///     man.dirc = dir;  man.walking = 1;
///     FUN_00491B1F(man);                         /* mapX/mapY += the delta, cell byte moved */
/// }
/// …and every later tick: walking += 2; if (walking >= 17) { stepFlags |= 1; walking = 0; }
/// ```
///
/// So the original's man is **in** the cell he is walking into for the whole
/// crossing, and `BattleFigure_Draw` (`0x004BDC31`) trails him `32 − 2·walking`
/// pixels behind it: 30, 26 … 2, then 0. **[V]**
///
/// **It used to compensate, and a compensation cannot fix an order.** The
/// runner counted `substep` 2 … 16 on the cell it was leaving and entered on
/// the last one, so this returned the cell the facing pointed into with
/// `walking = substep − 1`. That got the trail right and left two faults the
/// drawing cannot reach: a step refused *after* the count put the man back on
/// the square he
/// so he could turn mid-crossing and be drawn jumping sideways. 324 drawn
/// jumps of half a cell or more over a 42-figure battle; 0 once
/// `BattleRunner::step_one` took `BattleMan_Step`'s order. `docs/battle.md`
/// §13.6, `docs/decisions.md` C200.
///
/// **The trail is the mover's, not the pose's.** `BattleFigure_Draw` indexes
/// `g_walkOffset32[dirc][walking]` with the figure's own crossing counter; no
/// `Anim_*` handler touches it. Ours read `anim == Walking`, so a man the
/// melee arm re-posed mid-crossing — `BattleMan_StateMelee`'s `Anim_Strike` at
/// the top of the tick that drops him out (`00480000.c:1384`) — snapped 30 px
/// onto the cell he was still entering.
pub fn drawn_cell(f: &Fighter) -> ((i32, i32), u8) {
    let walking = if f.progress.free { 0 } else { f.progress.substep.min(16) as u8 };
    ((f.x as i32, f.y as i32), walking)
}

pub fn figure_origin(f: &Fighter, cam: Camera) -> (i32, i32) {
    let ((cx, cy), walking) = drawn_cell(f);
    let (ox, oy) = figures::walk_offset(f.facing, walking);
    (
        cam.wide.x(cx - cam.x as i32) + ox,
        cam.wide.y(cy - cam.y as i32) + oy,
    )
}

pub fn draw_figures(
    canvas: &mut Canvas,
    runner: &BattleRunner,
    assets: &BattleAssets,
    cam: Camera,
) -> usize {
    // `FUN_004BD938` collects every man within one cell of the viewport,
    // `FUN_004BDA92` bubble-sorts them by map y and `FUN_004BDB95` draws in
    // that order. The cell both of them read is `mapX`/`mapY`, which is the
    // cell a walking man is walking *into* — [`drawn_cell`]. A stable sort by y
    // reproduces the bubble sort, ties resolving to figure index either way.
    let (camx, camy) = (cam.x as i32, cam.y as i32);
    let mut order: Vec<(i32, usize)> = (0..runner.fighters.len())
        .filter_map(|i| {
            // A body the corpse state has counted out is gone — the original
            // frees the record, so `FUN_004BD938` never collects it.
            if runner.corpse_gone(i) {
                return None;
            }
            let ((x, y), _) = drawn_cell(&runner.fighters[i]);
            let inside = x >= camx + cam.wide.first() - 1
                && x <= camx + cam.wide.last() + 1
                && y >= camy + cam.wide.first_row() - 1
                && y <= camy + cam.wide.last_row() + 1;
            inside.then_some((y, i))
        })
        .collect();
    order.sort();

    let mut drawn = 0;
    for (_, i) in order {
        let f = &runner.fighters[i];
        let Some(sheet) = assets.sheet_for(f.side, f.troop) else { continue };

        let (cell_x, cell_y) = figure_origin(f, cam);

        // A knight rides; the horse goes down first — `FUN_004BE4DF`, through
        // the same clip.
        if f.troop == Troop::Knights {
            if let Some(horse) = &assets.horse {
                // **A shovelling knight's horse is held.** `Anim_DyingA2`
                // (`0x00487908`) returns for `troopType` 6 at
                // `00480000.c:3004-3006` before writing `horseFrame` (`+0x11`),
                // so the painter draws the byte the last walk, stand or strike
                // tick left — `Fighter::horse_frame`, not a fresh pose. Ours
                // recomputed it and stood the horse up mid-dig.
                let pose = match f.anim {
                    Anim::Shovelling => f.horse_frame as usize,
                    _ => figures::horse_frame(f.facing, f.anim, f.phase),
                };
                if let Some(frame) = horse.frame(pose) {
                    let w = frame.width as i32;
                    canvas.blit_clipped(
                        &frame,
                        cell_x + (TILE / 2 - w / 2),
                        cell_y - w / 2 + 8,
                        cam.wide.clip(),
                    );
                }
            }
        }

        let index = match f.troop.is_siege() {
            true => match engines::frame(f.troop, f.anim, f.facing, f.polar, f.phase) {
                Some(i) => i,
                None => continue,
            },
            // `docs/battle.md` §13.8: `dirc` (`+0x18`) drives the sub-cell
            // offset and the **walk** frame; `dirc2` (`+0x19`), copied to
            // `facingDrawn` (`+0x0D`) at the end of every handler, drives the
            // **strike** frame and is what `Anim_StandA2`'s fidget turns.
            false => {
                let facing = match f.anim {
                    Anim::Walking => f.facing,
                    // `Anim_DyingA2` (`00480000.c:3009`) takes the half-facing
                    // band from `dirc` as well — `(dirc & 6) >> 1` — and only
                    // then copies it into `facingDrawn` (`3017`).
                    Anim::Dying | Anim::Shovelling => f.facing,
                    // **A knight stands at `dirc`.** `Anim_StandA2`'s knight
                    // arm (`00480000.c:2896-2900`) overwrites the frame the
                    // fidget just computed with the bare `dirc`, so a standing
                    // knight's body never follows the shuffle — only the men
                    // on foot do. The horse sheet reads `dirc` too.
                    Anim::Idle if f.troop == Troop::Knights => f.facing,
                    Anim::Shooting => shooting_facing(assets.bow_by_arrow.get(), runner, i),
                    _ => f.facing_drawn,
                };
                figures::frame(f.troop, f.anim, facing, figures::pose_of(runner, i))
            }
        };
        let Some(frame) = sheet.frame(index) else { continue };
        let w = frame.width as i32;
        canvas.blit_clipped(
            &frame,
            cell_x + (TILE / 2 - w / 2),
            cell_y - w / 2 + 8 + engines::body_y_nudge(f.troop),
            cam.wide.clip(),
        );
        drawn += 1;

        // **The catapult's arm** — `FUN_004BE7BE`, a second sprite from
        // `Catarm1/2.pl8` over the carriage, from the *unnudged* cell corner
        // (the painter restores `g_drawX`/`g_drawY` before it calls this).
        if f.troop == Troop::Catapults {
            let swing = runner.sim.figures[f.sim].reload_counter;
            let arm = engines::arm_frame(f.facing, swing);
            if let Some(sheet) = assets.catarm[engines::arm_sheet(f.facing)].as_ref() {
                if let Some(frame) = sheet.frame(arm) {
                    let w = frame.width as i32;
                    canvas.blit_clipped(
                        &frame,
                        cell_x + (TILE / 2 - w / 2),
                        cell_y - w / 2 + 8,
                        cam.wide.clip(),
                    );
                }
            }
        }

        // **The ram's beam** — `FUN_004BEAB9`, two more `Engine.pl8` frames
        // above and below the carriage, and only while it is beating on a
        // gate. Neither carries the `+ 8` the body and the arm do.
        if f.troop == Troop::BatteringRams {
            if let Some(strips) = engines::ram_strips(f.anim, f.phase) {
                for (index, dy) in [strips.0, strips.1] {
                    let Some(frame) = sheet.frame(index) else { continue };
                    let w = frame.width as i32;
                    canvas.blit_clipped(
                        &frame,
                        cell_x + (TILE / 2 - w / 2),
                        cell_y - w / 2 + dy,
                        cam.wide.clip(),
                    );
                }
            }
        }
    }
    drawn
}

pub fn banner_frame(shield: u8, phase: u8) -> usize {
    BANNER_BASE + shield as usize * BANNER_PHASES as usize + (phase % BANNER_PHASES) as usize
}

/// **Which cell flies it.** `Battlefield_BuildCastle`'s structure code 6 — the
/// keep — is the one arm that sets cell byte `+2` bit `0x80`, and the frame
/// byte that carries code 6 in both structure tables is **0**. The overlap pass
/// branches on exactly that: `gfx ? FUN_004bd759(gfx) : FUN_004bd574()`. So the
/// keep cell, and only the keep cell, takes the banner. **[V]** — `code::KEEP`
/// in `l2_sim::siege`, and `frames_with_code(level, KEEP) == [0]` at every
/// level.
fn banner_cell(cell: l2_sim::terrain::Cell) -> bool {
    cell.flags2 & 0x80 != 0 && cell.gfx == 0
}

/// **The pass after the men** — `FUN_004BD355` (`0x004BD355`), which walks the
/// viewport plus a one-cell ring and, per cell, draws what overlaps the
/// figures and then that cell's missiles.
///
/// ```c
/// FUN_004bd938(); FUN_004bda92(); FUN_004bdb95();      /* collect, sort, draw */
/// for (row …) for (col …) {
///     if (cell[+2] & 0x80) { gfx = cell[+3]; gfx ? FUN_004bd759(gfx) : FUN_004bd574(); }
///     if (cell[+6]) FUN_004beed4(cell[+6]);            /* the missile list    */
/// }
/// ```
///
/// **`docs/battle.md` §13.7 named the wrong byte for the overlap pass.** It
/// reads *"a second terrain pass for cells flagged `0x04` on byte `+1`"*; the
/// test here is byte **`+2`** bit **`0x80`**, and the thing drawn is
/// terrain tile — it is `Engine.pl8` (a docked tower's stair,
/// [`engines::dock_overlay_frame`]) or `A2_miss.pl8` (`FUN_004BD574`'s animated
/// banner — [`banner_frame`]).
///
/// `banner` is the garrison's `(shield, phase)`: `g_units[g_battleArmyB]+0x02`
/// and `DAT_004E5B18`. `None` for a field battle, which has no keep cell.
pub fn draw_overlay_and_missiles(
    canvas: &mut Canvas,
    runner: &BattleRunner,
    assets: &BattleAssets,
    cam: Camera,
    banner: Option<(u8, u8)>,
) -> usize {
    // Every live missile, filed by the cell it stands on, in ascending slot
    // order — `Missile_LinkToCell` (`0x0046EFBE`) appends to the tail and
    // `Missile_UpdateAll` relinks slots 1 … 100 ascending every tick, so the
    // list a cell hands the renderer is in slot order.
    let mut by_cell: std::collections::BTreeMap<(i16, i16), Vec<usize>> = Default::default();
    for (slot, m) in runner.missiles.iter() {
        by_cell.entry((m.cell_y, m.cell_x)).or_default().push(slot);
    }

    let (camx, camy) = (cam.x as i32, cam.y as i32);
    let mut drawn = 0;
    let mut nth_fire = 0usize;
    for row in cam.wide.first_row() - 1..=cam.wide.last_row() + 1 {
        for col in cam.wide.first() - 1..=cam.wide.last() + 1 {
            let (mx, my) = (camx + col, camy + row);
            if mx < 0 || my < 0 || mx >= DIM as i32 || my >= DIM as i32 {
                continue;
            }
            let (px, py) = (cam.wide.x(col), cam.wide.y(row));

            dock_overlay(canvas, runner, assets, mx as usize, my as usize, px, py, cam.wide.clip());

            if let Some((shield, phase)) = banner {
                if banner_cell(runner.field.at(mx as usize, my as usize)) {
                    if let Some(sheet) = assets.missiles.as_ref() {
                        if let Some(frame) = sheet.frame(banner_frame(shield, phase)) {
                            // `g_drawX += 0x10 - (w >> 1); g_drawY += 0x10 - (w >> 1);`
                            // — the *width* on both axes, as `FUN_004BD759`
                            // beside it also does. Reproduced, not corrected.
                            let w = frame.width as i32;
                            canvas.blit_clipped(&frame, px + (TILE / 2 - w / 2), py + (TILE / 2 - w / 2), cam.wide.clip());
                        }
                    }
                }
            }

            let Some(slots) = by_cell.get(&(my as i16, mx as i16)) else { continue };
            for &slot in slots.iter().take(missiles::CELL_LIST_LIMIT) {
                let m = runner.missiles.get(slot);
                let Some(index) = missiles::frame(m) else { continue };
                let Some(sheet) = assets.missiles.as_ref() else { continue };
                let Some(frame) = sheet.frame(index) else { continue };
                // A missile's position is already in pixels: thirty-seconds
                // of a cell, and a cell is 32 pixels. `DAT_004E5D44` is
                // `tileSize / 2` and is the whole of the centring — no
                // sprite-width term, unlike every figure on the field.
                let mut x = cam.wide.x(0) + (m.x as i32 - camx * TILE) + TILE / 2;
                let mut y = cam.wide.y(0) + (m.y as i32 - camy * TILE) + TILE / 2;
                if m.class == l2_sim::missile::CLASS_FIRE {
                    let (jx, jy) = missiles::jitter(runner.tick, nth_fire);
                    nth_fire += 1;
                    x += jx;
                    y += jy;
                }
                canvas.blit_clipped(&frame, x, y, cam.wide.clip());
                drawn += 1;
            }
        }
    }
    drawn
}

/// **A docked siege tower's stair** — `FUN_004BD759` (`0x004BD759`), one of
/// `Engine.pl8` frames `0x1F … 0x22` over the centre cell of the 3 × 3
/// `FUN_00491492` leaves behind, drawn after the men so the tower's top
/// overlaps them. Centred `(0x10 - w / 2)` on **both** axes.
fn dock_overlay(
    canvas: &mut Canvas,
    runner: &BattleRunner,
    assets: &BattleAssets,
    mx: usize,
    my: usize,
    px: i32,
    py: i32,
    clip: Clip,
) {
    let cell = runner.field.at(mx, my);
    if cell.flags & 1 == 0 {
        return;
    }
    let Some(index) = engines::dock_overlay_frame(cell.gfx) else { return };
    let Some(sheet) = assets.engine.as_ref() else { return };
    let Some(frame) = sheet.frame(index) else { return };
    let w = frame.width as i32;
    canvas.blit_clipped(&frame, px + (TILE / 2 - w / 2), py + (TILE / 2 - w / 2), clip);
}

/// **The overview panel, `rows` rows of it starting at `row`** —
/// `FUN_004BC51A(param_1, param_2)` (`0x004BC51A`), the painter
/// `Battle_LoadAssets` registers and `Battle_Frame` schedules.
///
/// ```c
/// DAT_004E6588 = stride * width * param_1;              /* the first cell   */
/// g_drawY      = param_1 * 2 + _DAT_004E5D60;           /* 24 + 2 a row     */
/// for (row = param_1; row < param_1 + param_2; row++) {
///     g_drawX = DAT_004E5D68;                           /* 480              */
///     for (col = 0; col < width; col++) {
///         flags = cell[+2];  occupant = cell[+5];
///         if (g_mapRedraw || (flags & 3)) {
///             if (occupant == 0) {  /* terrain: frame cell[+3], sheet by flags & 0x1C */ }
///             else {
///                 colour = men[occupant].owner == 6 ? 6
///                        : g_realms[men[occupant].owner].shieldIndex;
///                 if (colour != 0) Pl8_DrawFrameHere(t2_spri, colour, …);
///             }
///         }
///         g_drawX += 2;
///     }
///     g_drawY += 2;
/// }
/// ```
///
/// The cell a walking man occupies is the one he is walking *into*
/// ([`drawn_cell`]): `FUN_00491B1F` moves his cell byte at the start of the
/// crossing, and `+5` is that byte.
///
/// **And one branch that is dead in a battle**: column 0 draws `t2_spri` frame
/// 0 when `g_appPhase == 3`, and `g_appPhase` is past 8 by the time `App_Draw`
/// runs, let alone a battle. **[V]** on `g_appPhase`'s two writes.
///
/// There is **no viewport rectangle** anywhere in `FUN_004BC51A`, and nothing
/// else writes inside `(0x1E0, 0x18)`–`(0x280, 0xB8)`.
pub fn draw_overview_rows(
    raster: &mut Canvas,
    field: &Battlefield,
    occupants: &[u8],
    sheets: &OverviewSheets,
    row: usize,
    rows: usize,
) {
    for y in row..(row + rows).min(DIM) {
        for x in 0..DIM {
            let (px, py) = (x as i32 * OVERVIEW_SCALE, y as i32 * OVERVIEW_SCALE);
            let colour = occupants.get(y * DIM + x).copied().unwrap_or(0);
            let cell = field.at(x, y);
            let frame = if colour == 0 {
                match cell.tileset() {
                    0 => sheets.tiles.frame(cell.gfx as usize),
                    _ => sheets.tiles2.as_ref().and_then(|s| s.frame(cell.gfx as usize)),
                }
            } else {
                sheets.men.frame(colour as usize)
            };
            if let Some(frame) = frame {
                raster.blit_opaque(&frame, px, py);
            }
        }
    }
}

/// One whole frame, in the original's order: the terrain
/// (`FUN_004BCBDC`), the men sorted by map y (`FUN_004BD938` →
/// `FUN_004BDA92` → `FUN_004BDB95`), then the per-cell pass that puts what
/// overlaps them and the missiles on top (`FUN_004BD355`).
///
/// The terrain's two sheets come from the [`Ground`] — C201 — and the third
/// pass from C202; the passes are independent,
/// take both.
pub fn draw(
    canvas: &mut Canvas,
    runner: &BattleRunner,
    assets: &BattleAssets,
    ground: Ground,
    cam: Camera,
    banner: Option<(u8, u8)>,
) -> usize {
    let art = assets.ground(ground);
    draw_terrain(canvas, &runner.field, &art.tiles, art.tiles2.as_ref(), cam);
    let figures = draw_figures(canvas, runner, assets, cam);
    draw_overlay_and_missiles(canvas, runner, assets, cam, banner);
    figures
}

pub fn follow(runner: &BattleRunner) -> Camera {
    let centre_of = |pick: &dyn Fn(usize) -> bool| -> Option<Camera> {
        let (mut sx, mut sy, mut n) = (0i32, 0i32, 0i32);
        for (i, f) in runner.fighters.iter().enumerate() {
            if runner.is_alive(i) && pick(i) {
                sx += f.x as i32;
                sy += f.y as i32;
                n += 1;
            }
        }
        (n > 0).then(|| Camera::centred_on((sx / n) as usize, (sy / n) as usize))
    };

    centre_of(&|i| runner.fighters[i].anim == Anim::Attacking)
        .or_else(|| centre_of(&|i| runner.fighters[i].side == SIDE_A))
        .or_else(|| centre_of(&|_| true))
        .unwrap_or_else(|| Camera::centred_on(DIM / 2, DIM / 2))
}


/// The facing of the arrow this man looses: `Missile_Spawn` (`0x0046E767`) takes `Dir_FromDelta`, `Missile_SetupLine` (`0x00493CB9`) snaps it to an axis (B324).
pub(super) fn arrow_facing(runner: &BattleRunner, i: usize) -> Option<u8> {
    let me = &runner.fighters[i];
    let aim = match runner.sim.figures[me.sim].target {
        Some(t) => runner.fighters.iter().find(|f| f.sim == t).map(|o| (o.x, o.y))?,
        // a volley at the ground aims at the unit's cell, `closing_aim` (`0x00484BF9`)
        None => me.target,
    };
    l2_sim::facing::facing_from_delta(aim.0 as i32 - me.x as i32, aim.1 as i32 - me.y as i32)
}

/// The facing a man is drawn at while he shoots: the arrow's when the switch is set, else his own `facing_drawn`.
pub(super) fn shooting_facing(by_arrow: bool, runner: &BattleRunner, i: usize) -> u8 {
    by_arrow.then(|| arrow_facing(runner, i)).flatten().unwrap_or(runner.fighters[i].facing_drawn)
}
