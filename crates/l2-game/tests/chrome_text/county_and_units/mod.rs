mod garrison_and_mercenaries;
mod unit_panels;
mod zoom_and_battle;
mod foraging_and_shoot;

use super::*;
use super::png_part::*;
use l2_game::shell::font::Font;
use l2_game::Game;
use l2_view::Canvas;

const LEAD: i32 = 4;
const SPACE: i32 = 4;
const TRAILER: i32 = 4;

fn own_county(game: &Game) -> u8 {
    (1..=game.kingdom.county_count as u8)
        .find(|&id| game.is_players(id))
        .expect("the local player holds a county")
}

fn find_on_row_from(
    canvas: &Canvas,
    f: &Font,
    s: &str,
    colour: u8,
    y: i32,
    from: i32,
) -> Option<i32> {
    let mut probe = Canvas::new(canvas.width - from as usize, canvas.height);
    for py in 0..canvas.height {
        for px in from as usize..canvas.width {
            probe.set(px - from as usize, py, canvas.at(px, py));
        }
    }
    find_on_row(&probe, f, s, colour, y).map(|x| x + from)
}

