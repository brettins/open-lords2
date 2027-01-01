//! B277 (#23) and B295 (#32): a skirmish's battle reads the bugs page and the last battle's rally request.
use super::skirmish_tests::page12;
use super::*;

/// The skirmish's battle plays by the bugs the player ticked (B277, #23). Ablation: `runner.ai.quirks`
/// in `skirmish_start.rs`.
#[test]
fn a_skirmish_battle_plays_by_the_bugs_page() {
    let (mut game, assets) = world!();
    game.prefs.fixes = l2_net::Quirks::FAITHFUL;
    game.prefs.fixes.set_reproduced(l2_net::Quirk::MopUpSoldierStopsAfterKill, false);
    let mut s = page12(&mut game, &assets);
    click(&mut s, &mut game, &assets, 600, 440);
    let b = game.battle.as_ref().expect("the skirmish raised a battle");
    assert!(b.runner.ai.quirks.is_fixed(l2_net::Quirk::MopUpSoldierStopsAfterKill));
    assert!(b.runner.ai.quirks.reproduces(l2_net::Quirk::MopUpIgnoresOrders));
}

/// B295: a skirmish reads the rally request the last battle left. Ablation: `rally_in` in `skirmish_start.rs`.
#[test]
fn a_skirmish_starts_with_the_rally_request_the_last_battle_left() {
    let (mut game, assets) = world!();
    game.prefs.fixes = l2_net::Quirks::FAITHFUL;
    game.kingdom.campaign.ai_rally = (true, 33, 41);
    let mut s = page12(&mut game, &assets);
    click(&mut s, &mut game, &assets, 600, 440);
    let ai = &game.battle.as_ref().expect("the skirmish raised a battle").runner.ai;
    assert_eq!((ai.rally_request, ai.rally_x, ai.rally_y), (true, 33, 41));
}
