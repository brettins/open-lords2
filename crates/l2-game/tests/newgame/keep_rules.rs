//! B387, C456: `Campaign_LoadEntry` (`0x00499E5D`) resets the Advanced page's four rows on every campaign map.

use super::campaign::walk_to_campaign;
use super::*;
use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::scenario;
use l2_game::screen::{Ctx, Screen};
use l2_game::screens::conquest::ConquestScreen;
use l2_game::Game;
use l2_kingdom::kingdom::Options;
use l2_kingdom::victory::Outcome;

/// Play row 0 with all four Advanced options changed from the defaults, end it with `outcome`, and start the next map.
fn next_map(assets: &Assets, fixed: bool, outcome: Outcome) -> Game {
    let mut game = Game::new(scenario::SEED);
    walk_to_campaign(assets, &mut game, false);
    game.presentation_quirks.next_map_keeps_the_rules = fixed;
    let o = &mut game.kingdom.options;
    (o.advanced_farming, o.armies_eat, o.exploration, o.fight_humans_only_byte) = (true, true, true, 0);
    o.siege_pack_events = true;
    (o.difficulty, o.time_limit) = (3, 99);
    game.campaign.outcome = outcome;
    game.campaign.enter_conquest_screen();
    let mut end = ConquestScreen::new();
    for e in [Event::Click { x: 0, y: 0 }, Event::Release { x: 0, y: 0 }] {
        end.handle(e, &mut Ctx { game: &mut game, assets });
    }
    game
}

/// The Advanced page's four rows, and C455's.
fn rules(o: &Options) -> (bool, bool, bool, u8, bool) {
    (o.advanced_farming, o.armies_eat, o.exploration, o.fight_humans_only_byte, o.siege_pack_events)
}

/// Ablation: any line of `Settings::keep_rules`; `keep_rules` copying difficulty or the time limit.
#[test]
fn the_next_map_keeps_the_four_rules_and_nothing_else() {
    let assets = assets!();
    for (outcome, slot) in [(Outcome::Won, 12), (Outcome::Lost, 17)] {
        let game = next_map(&assets, true, outcome);
        assert_eq!(game.map_slot, slot, "{outcome:?}");
        assert_eq!(rules(&game.kingdom.options), (true, true, true, 0, true), "{outcome:?}");
        assert_eq!((game.kingdom.options.difficulty, game.kingdom.options.time_limit), (0, 0), "the row's own");
    }
}

/// Ablation: `keep.then_some` to `Some` in `ConquestScreen::next_game`.
#[test]
fn with_the_original_bug_kept_the_next_map_resets_them() {
    let assets = assets!();
    let game = next_map(&assets, false, Outcome::Won);
    assert_eq!(game.map_slot, 12);
    assert_eq!(rules(&game.kingdom.options), (false, false, false, 1, false), "Campaign_LoadEntry 0x00499E5D");
}

/// Ablation: `start_campaign` passing `Some(ctx.game.kingdom.options)`.
#[test]
fn a_new_campaign_starts_at_the_defaults() {
    let assets = assets!();
    let mut game = next_map(&assets, true, Outcome::Won);
    walk_to_campaign(&assets, &mut game, false);
    assert_eq!(rules(&game.kingdom.options), (false, false, false, 1, false));
}
