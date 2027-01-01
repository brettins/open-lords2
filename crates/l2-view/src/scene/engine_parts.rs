//! The pictures a siege engine is drawn from, and which engine is drawn at a pixel.

use std::sync::Arc;

use l2_formats::DecodedFrame;
use l2_sim::fire::is_engine;
use l2_sim::runner::BattleRunner;

use super::*;

/// Engine or pot `i`'s pictures in drawing order, each with its top-left corner in the field's plane.
pub(super) fn engine_parts(runner: &BattleRunner, assets: &BattleAssets, cam: Camera, i: usize) -> Vec<(Arc<DecodedFrame>, i32, i32)> {
    let f = &runner.fighters[i];
    let (x, y) = figure_origin(f, cam);
    let placed = |frame: Arc<DecodedFrame>, dy: i32| {
        let half = frame.width as i32 / 2;
        (frame, x + TILE / 2 - half, y - half + dy)
    };
    let Some(sheet) = assets.engine.as_ref() else { return Vec::new() };
    let Some(body) = engines::frame(f.troop, f.anim, f.facing, f.polar, f.phase).and_then(|k| sheet.frame(k)) else {
        return Vec::new();
    };
    let mut parts = vec![placed(body, 8 + engines::body_y_nudge(f.troop))];
    let g = &runner.sim.figures[f.sim];
    // **The catapult's arm** — `FUN_004BE7BE`, a second sprite from
    // `Catarm1/2.pl8` over the carriage, from the *unnudged* cell corner
    // (the painter restores `g_drawX`/`g_drawY` before it calls this).
    if f.troop == Troop::Catapults {
        let arm = assets.catarm[engines::arm_sheet(f.facing)].as_ref();
        parts.extend(arm.and_then(|s| s.frame(engines::arm_frame(f.facing, g.reload_counter))).map(|p| placed(p, 8)));
    }
    // **The ram's beam** — `FUN_004BEAB9`, two more `Engine.pl8` frames
    // above and below the carriage, and only while it is beating on a
    // gate. Neither carries the `+ 8` the body and the arm do.
    if f.troop == Troop::BatteringRams {
        if let Some((upper, lower)) = engines::ram_strips(g.state == l2_sim::figure::State::Battering, f.phase) {
            parts.extend([upper, lower].into_iter().filter_map(|(k, dy)| Some(placed(sheet.frame(k)?, dy))));
        }
    }
    parts
}

/// The living engine `keep` admits that is drawn at pixel `at` of the field's plane, the front one of two. `[I]` ours, B399.
pub fn engine_at(runner: &BattleRunner, assets: &BattleAssets, cam: Camera, at: (i32, i32), keep: impl Fn(usize) -> bool) -> Option<usize> {
    let paints = |(p, x, y): &(Arc<DecodedFrame>, i32, i32)| {
        let (dx, dy, w) = (at.0 - x, at.1 - y, p.width as i32);
        (0..w).contains(&dx) && (0..p.height as i32).contains(&dy) && p.opaque[(dy * w + dx) as usize]
    };
    (0..runner.fighters.len())
        .filter(|&i| {
            let f = &runner.fighters[i];
            is_engine(f.troop) && runner.sim.figures[f.sim].is_alive() && keep(i)
        })
        .filter(|&i| engine_parts(runner, assets, cam, i).iter().any(paints))
        .max_by_key(|&i| (runner.fighters[i].y, i))
}
