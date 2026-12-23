//! C315: a skirmish's battle plays the player's own bug-fix choices.
use super::skirmish_tests::page12;
use super::*;

/// Ablation, run: drop `runner.ai.quirks = ctx.game.own_quirks()` from `skirmish_start`.
#[test]
fn a_skirmish_plays_the_players_bug_fixes() {
    let (mut game, assets) = world!();
    game.prefs.fixes.set_reproduced(l2_net::Quirk::BoxWrapsPastLastColumn, false);
    let mut s = page12(&mut game, &assets);
    click(&mut s, &mut game, &assets, 500, 185 + 2 * 16 + 7);
    click(&mut s, &mut game, &assets, 600, 440);
    let b = game.battle.as_ref().expect("the skirmish raised a battle");
    assert!(b.runner.ai.quirks.is_fixed(l2_net::Quirk::BoxWrapsPastLastColumn));
}
