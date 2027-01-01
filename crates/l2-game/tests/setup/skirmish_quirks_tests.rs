//! C315: a skirmish's battle plays the player's own bug-fix choices.
use super::skirmish_tests::page12;
use super::*;

/// Ablation, run: drop `runner.ai.quirks = ctx.game.own_quirks()` from `skirmish_start`.
#[test]
fn a_skirmish_plays_the_players_bug_fixes() {
    let (mut game, assets) = world!();
    game.prefs.fixes = l2_net::Quirks::FAITHFUL;
    game.prefs.fixes.set_reproduced(l2_net::Quirk::BoxWrapsPastLastColumn, false);
    let mut s = page12(&mut game, &assets);
    click(&mut s, &mut game, &assets, 500, 185 + 2 * 16 + 7);
    click(&mut s, &mut game, &assets, 600, 440);
    let b = game.battle.as_ref().expect("the skirmish raised a battle");
    assert!(b.runner.ai.quirks.is_fixed(l2_net::Quirk::BoxWrapsPastLastColumn));
}

/// #369. Ablation: drop `ctx.game.kingdom.options.quirks = ctx.game.own_quirks()` from `skirmish_start`.
#[test]
fn a_saved_skirmish_loads_with_the_players_bug_fixes() {
    let (mut game, assets) = world!();
    game.prefs.fixes = l2_net::Quirks::FAITHFUL;
    game.prefs.fixes.set_reproduced(l2_net::Quirk::BoxWrapsPastLastColumn, false);
    let mut s = page12(&mut game, &assets);
    click(&mut s, &mut game, &assets, 500, 185 + 2 * 16 + 7);
    click(&mut s, &mut game, &assets, 600, 440);
    let bytes = l2_game::save::encode(&game);
    let loaded = l2_game::save::decode(&bytes, l2_kingdom::tables::Tables::DEFAULT).expect("the save loads");
    let b = loaded.battle.as_ref().expect("the battle came back");
    assert!(b.skirmish && b.runner.ai.quirks.is_fixed(l2_net::Quirk::BoxWrapsPastLastColumn));
}

/// #369, #370. Ablation: the `game.battle` copy in `SetQuirk::run`; the kingdom write in `skirmish_start`.
#[test]
fn a_tick_in_a_skirmish_reaches_the_battle_and_the_players_choices() {
    use l2_game::screens::options;
    let (mut game, assets) = world!();
    let q = l2_net::Quirk::BoxWrapsPastLastColumn;
    game.prefs.fixes = l2_net::Quirks::FAITHFUL;
    game.kingdom.options.quirks.set_reproduced(l2_net::Quirk::HarvestIgnoresLabourCap, false);
    let mut s = page12(&mut game, &assets);
    click(&mut s, &mut game, &assets, 500, 185 + 2 * 16 + 7);
    click(&mut s, &mut game, &assets, 600, 440);
    let row = options::quirk_rows().into_iter().find(|r| matches!(r.home, options::Home::Behavioural(b) if b == q)).unwrap();
    options::set_quirk(row, false, &mut game);
    assert!(game.battle.as_ref().unwrap().runner.ai.quirks.is_fixed(q), "the battle plays the tick");
    assert!(game.prefs.fixes.is_fixed(q), "the player's own choices take it");
}
