use super::*;

/// The map and what stands on it, in the zoom's plane: the frame, or C422's finer one.
pub(crate) fn draw_ground(screen: &MapScreen, canvas: &mut Canvas, ctx: &Ctx) {
    let ink = &ctx.assets.ink;
    let game = &ctx.game;
    let k = &game.kingdom;
    let clip = screen.map_clip();

    canvas.copy_plane(&screen.base);
    l2_net::trace_do!(l2_net::trace_draw::replay("map-base"););


    let debug = game.prefs.debug_overlay;
    for id in k.county_ids().filter(|_| debug) {
        let (ax, ay) = (game.anchor_x[id] as usize, game.anchor_y[id] as usize);
        if game.hides_tile(l2_kingdom::map::index(ax as u8, ay as u8)) {
            continue;
        }
        let Some((cx, cy)) = campaign::tile_centre(screen.view, &screen.zoom, ax, ay) else {
            continue;
        };
        let owner = k.counties[id].owner as usize;
        let colour = ink.realm.get(owner).copied().unwrap_or(ink.dim);
        fill_clipped(
            canvas,
            cx - MARKER - 1,
            cy - MARKER - 1,
            MARKER * 2 + 3,
            ink.background,
            clip,
        );
        fill_clipped(
            canvas,
            cx - MARKER,
            cy - MARKER,
            MARKER * 2 + 1,
            colour,
            clip,
        );
    }

    screen.draw_far_box(ctx, canvas, debug);

    if debug && game.is_players(game.selected) {
        for (tile, kind) in k.field_tiles(game.selected as usize) {
            if game.hides_tile(tile) {
                continue;
            }
            let (tx, ty) = l2_kingdom::map::coords(tile);
            let Some((cx, cy)) =
                campaign::tile_centre(screen.view, &screen.zoom, tx as usize, ty as usize)
            else {
                continue;
            };
            let m = brush::FIELD_MARKER;
            fill_clipped(
                canvas,
                cx - m - 1,
                cy - m - 1,
                m * 2 + 3,
                ink.background,
                clip,
            );
            fill_clipped(
                canvas,
                cx - m,
                cy - m,
                m * 2 + 1,
                field_colour(ink, kind),
                clip,
            );
        }
    }

    // [D] `FUN_00405602` draws each tile's herd or flag (`FUN_004071A0`) in one lattice-ordered pass [V]; ours draws every herd, then
    // every flag, so a town's 32 × 24 banner lies over the 58 × 30 meadow down and to its right.
    // Map_DrawFrame 0x004050F6 00400000.c:2830: the Sprite_TopIt pass (FUN_00405602) before the armies (FUN_00405487).
    if ctx.game.presentation_quirks.units_in_depth_order {
        // B298 fixed.
        draw_by_row(screen, canvas, ctx, clip);
    } else {
        draw_herds(screen, canvas, ctx, clip);
        draw_damage(screen, canvas, ctx, clip);
        draw_flags(screen, canvas, ctx, clip);
        draw_path_preview(screen, canvas, ctx, clip);
        draw_units(screen, canvas, ctx, clip);
    }
}
