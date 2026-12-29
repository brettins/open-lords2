mod fog_tests;
mod march_tests;
mod hover_frame_tests;

use super::*;
use l2_game::game::Assets;
use l2_game::screens::map::MapScreen;
use l2_game::Game;
use l2_view::Canvas;

fn paint_at(game: &mut Game, assets: &Assets, x: u8, y: u8) -> (MapScreen, Canvas) {
    let mut screen = MapScreen::new();
    draw(&mut screen, game, assets);
    screen.centre_on_tile(x as usize, y as usize);
    let canvas = draw(&mut screen, game, assets);
    (screen, canvas)
}

fn map_pixels_differ(a: &Canvas, b: &Canvas, clip: l2_view::Clip) -> usize {
    a.pixels
        .iter()
        .zip(b.pixels.iter())
        .enumerate()
        .filter(|&(i, (p, q))| {
            let (x, y) = ((i % a.width) as i32, (i / a.width) as i32);
            p != q && clip.contains(x, y)
        })
        .count()
}

