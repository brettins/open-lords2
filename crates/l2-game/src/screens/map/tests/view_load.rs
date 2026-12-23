#![allow(unused_imports)]
use super::super::*;

fn open_at(row: i32, col: i32, frame_w: i32) -> (MapScreen, crate::Game, crate::game::Assets) {
    let mut game = crate::Game::new(1);
    let mut assets = crate::game::Assets::placeholder();
    assets.frame_w = frame_w;
    game.loaded_view = Some((row, col));
    let mut s = MapScreen::new();
    s.update(&mut Ctx { game: &mut game, assets: &assets });
    (s, game, assets)
}

fn load(game: &mut crate::Game, view: (i32, i32), far: bool) {
    game.worlds = game.next_world();
    game.loaded_view = Some(view);
    game.loaded_far = far;
}

/// #346, FUN_004976A1 0x004976A1: a load from inside a game puts the map where the save left it.
/// Ablation: drop `self.opened = false` in `follow_the_load` and the map stays at the scrolled view.
#[test]
fn a_load_from_inside_a_game_shows_the_saved_view() {
    let (mut s, mut game, assets) = open_at(40, 20, 640);
    for _ in 0..5 {
        s.scroll(Dir::E);
    }
    assert_ne!(s.view, Viewport::new(40, 20));
    load(&mut game, (30, 10), false);
    s.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(s.view, Viewport::new(30, 10));
    assert_eq!(s.original_view(), s.view);
}

/// #268, FUN_004976A1 0x004976A1 `Map_SetZoom(g_mapZoom)`: a save made zoomed in loads zoomed in.
/// Ablation: drop `self.set_zoom(ctx, NEAR)` in `follow_the_load` and the map stays far.
#[test]
fn a_load_zoomed_out_then_a_save_zoomed_in_comes_back_zoomed_in() {
    let (mut s, mut game, assets) = open_at(40, 20, 640);
    s.toggle_zoom(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(s.zoom.id, FAR.id);
    load(&mut game, (30, 10), false);
    s.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(s.zoom.id, NEAR.id);
    assert_eq!(s.view, Viewport::new(30, 10));
}

/// #268: a save made zoomed out loads zoomed out and zooming in returns to the saved near view.
/// Ablation: drop the `loaded_far` arm of `open_on_the_player`; a far save is also loaded with no town to open on.
#[test]
fn a_save_made_zoomed_out_loads_zoomed_out() {
    let (mut s, mut game, assets) = open_at(40, 20, 640);
    load(&mut game, (30, 10), true);
    s.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(s.zoom.id, FAR.id);
    assert!(game.map_zoom_far, "the flag the sound director reads follows at once");
    s.toggle_zoom(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(s.view, Viewport::new(30, 10));
}

/// #268: a far save loads far with no near view in it, and an original far save shows the far view it
/// was saved at (`Map_SetZoom(g_mapZoom)` re-centres nothing). Ablation: drop the `loaded_far_view` arm.
#[test]
fn a_far_save_with_no_near_view_loads_far_at_its_own_far_view() {
    let mut game = crate::Game::new(1);
    let assets = crate::game::Assets::placeholder();
    game.loaded_far = true;
    let mut s = MapScreen::new();
    s.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!((s.zoom.id, s.view), (FAR.id, Viewport::new(0x0C, 0x0E).clamped(&s.zoom)));
    let (mut s, mut game, assets) = open_at(40, 20, 640);
    game.worlds = game.next_world();
    game.loaded_far = true;
    game.loaded_far_view = Some((0, 0x0D));
    s.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!((s.zoom.id, s.view), (FAR.id, Viewport::new(0, 0x0D).clamped(&s.zoom)));
}

/// C320: a rejoining seat and a resumed game's joiners keep their own view; the host's is dropped.
/// Ablation: empty `Game::forget_map_view`; `resync::rebuild` and `resume::build` call it (not run here).
#[test]
fn a_host_view_is_forgotten() {
    let mut game = crate::Game::new(1);
    (game.loaded_view, game.loaded_far, game.map_near_view) = (Some((1, 2)), true, Some((1, 2)));
    game.forget_map_view();
    assert_eq!((game.loaded_view, game.loaded_far, game.map_near_view, game.map_zoom_far), (None, false, None, false));
}

/// #346: the map publishes the near view a save keeps, zoomed out too; a world that moved with no
/// view in it (a resync) leaves the map alone.
/// Ablation: publish `self.view.row` at far, or reopen on every move of `worlds`.
#[test]
fn the_map_publishes_its_near_view_and_a_viewless_world_leaves_it() {
    let (mut s, mut game, assets) = open_at(40, 20, 640);
    s.scroll(Dir::E);
    s.toggle_zoom(&mut Ctx { game: &mut game, assets: &assets });
    s.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(game.map_near_view, Some((40, 21)));
    game.worlds = game.next_world();
    s.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(s.zoom.id, FAR.id);
}

/// #345 [D]: after a load, a change of width and a village click alike, the original's 8 columns
/// are the middle of the drawn ones, so the county the tally picks is the one in the middle.
/// Ablation: drop `centred_view` from `fit` and the 1280 resize leaves them at the right.
#[test]
fn the_originals_columns_are_the_middle_of_a_wide_view_after_a_load_and_a_resize() {
    let middle = |s: &MapScreen| s.view.col + (s.zoom.cols - NEAR.cols) / 2;
    for fw in [853, 960, 1280, 1920] {
        let (loaded, ..) = open_at(40, 28, fw);
        assert_eq!(middle(&loaded), loaded.orig_col, "a load at {fw}");
        let (mut resized, mut game, mut assets) = open_at(40, 28, 640);
        assets.frame_w = fw;
        resized.update(&mut Ctx { game: &mut game, assets: &assets });
        assert_eq!(middle(&resized), resized.orig_col, "a resize to {fw}");
        assert_eq!(resized.view, loaded.view, "the same view either way at {fw}");
        assert_eq!(resized.saved, loaded.saved, "the same view to zoom back to at {fw}");
    }
}
