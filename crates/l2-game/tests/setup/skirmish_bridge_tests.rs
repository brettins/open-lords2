use super::*;
use super::skirmish_tests::{self, page12};

/// `Battle_GateButton` (`0x0043BBE7`) asks who owns `g_units[g_battleArmyB]`, the defender's record in a
/// skirmish too (`FUN_0042BA40`, `00420000.c:4673-4691`). Ablation: the `live.skirmish` arm of `side_owner`.
#[test]
fn the_player_who_holds_a_skirmish_castle_can_lower_its_drawbridge() {
    let (mut game, assets) = world!();
    let mut s = page12(&mut game, &assets);
    let mut troops = skirmish_tests::table();
    troops.rows.iter_mut().flatten().flatten().for_each(|n| *n = [40, 40, 40, 40, 40, 40, 40, 0, 0, 0, 0]);
    s.set_troops(troops);
    click(&mut s, &mut game, &assets, 470, 299 + 7);
    click(&mut s, &mut game, &assets, 500, 185 + 5 * 16 + 7);
    click(&mut s, &mut game, &assets, 600, 440);
    assert!(game.battle.as_ref().unwrap().runner.has_drawbridge());
    let mut field = l2_game::screens::battlefield::BattlefieldScreen::new();
    field.handle(Event::Click { x: 561, y: 462 }, &mut Ctx { game: &mut game, assets: &assets });
    assert!(!game.battle.as_ref().unwrap().runner.has_drawbridge());
}
