//! #351: Go names the two realms, so the ratings and masters sheets have words to draw.
#![allow(unused_imports)]
use super::skirmish_tests::page12;
use super::*;
use l2_game::screens::setup::skirmish::{ROW_BASE, SKIRMISH_LORD};

fn go(s: &mut SetupScreen, game: &mut Game, assets: &Assets) {
    let t = click(s, game, assets, 600, 440);
    assert_eq!(t, Transition::Push(ScreenId::Battlefield));
}

/// `FUN_00433155` :772 `Player_SetHuman`, `FUN_004013BC` trim, `FUN_0042BA40` :4642-4650 group 7.
/// Ablation: delete `name_the_skirmish_lords` and both names stay as the loaded game had them.
#[test]
fn go_names_the_local_realm_and_the_foe() {
    let (mut game, assets) = world!();
    game.player_names = [l2_game::text::PlayerName::EMPTY; l2_kingdom::realm::MAX_REALMS];
    let mut s = page12(&mut game, &assets);
    go(&mut s, &mut game, &assets);
    let foe = l2_game::screens::ratings::skirmish_opponent(game.player) as usize;
    assert_eq!(game.player_names[game.player as usize].as_str(), "Player1", "trailing spaces trimmed");
    assert_eq!(game.player_names[foe].as_str(), assets.shell.text(7, SKIRMISH_LORD[0] as usize));
}

/// Ablation: index `SKIRMISH_LORD` by `row` alone, and castle row 2 reads lord 3, not 4.
#[test]
fn the_foe_is_the_tables_lord_for_the_category_and_row() {
    let (mut game, assets) = world!();
    let mut s = page12(&mut game, &assets);
    click(&mut s, &mut game, &assets, 470, 299 + 7);
    click(&mut s, &mut game, &assets, 500, 185 + 2 * 16 + 7);
    assert_eq!((s.skirmish().kind, s.skirmish().row), (2, 2));
    assert_eq!(s.skirmish().foe_lord(), 4);
    go(&mut s, &mut game, &assets);
    let foe = l2_game::screens::ratings::skirmish_opponent(game.player) as usize;
    assert_eq!(game.player_names[foe].as_str(), assets.shell.text(7, 4));
}

/// `FUN_00434174` :1389-1396 sets category 3 and leaves `DAT_0056D590`: the foe is `table[35 + old row]`.
/// Ablation: reset `row` in `choose_file`.
#[test]
fn picking_a_skr_keeps_the_row_the_foe_is_read_from() {
    let mut s = l2_game::screens::setup::skirmish::Skirmish::default();
    s.row = 1;
    s.choose_file("A.SKR");
    assert_eq!(s.foe_lord(), SKIRMISH_LORD[ROW_BASE[3] + 1]);
    assert_eq!(s.foe_lord(), 4);
}
