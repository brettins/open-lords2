mod terrain_part;
mod battle_part;
mod ui;
mod sprites;

use super::*;
use std::path::Path;
use l2_view::figures::Colour;
use l2_view::scene::BattleAssets;

fn load_assets(dir: &Path) -> BattleAssets {
    BattleAssets::load(
        |name| read(dir, name).ok_or_else(|| format!("{name} not found")),
        Colour::Red,
        Colour::Blue,
    )
    .expect("battle assets load")
}
