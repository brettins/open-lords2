use super::*;
use l2_game::screens::info::Target;

/// CNEW-edgescroll: a player's field panel, opened from the new columns of a wide frame, closed as the
/// pointer moved toward it. Ablation, run: drop the `scroll_dir` check in `InfoScreen::update`
/// and the column 0 row fails.
#[test]
fn the_info_panel_over_a_wide_map_closes_only_at_the_frames_edge() {
    let mut game = Game::new(0x7195);
    game.player = 1;
    game.prefs.tip_screens = false;
    game.kingdom.set_county_count(6);
    l2_testkit::chain_neighbours!(game.kingdom);
    game.kingdom.counties[1].owner = 1;
    game.selected = 1;
    let mut assets = Assets::placeholder();
    assets.frame_w = 960;
    let panel = ScreenId::Info(Target::Tile(0));
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(panel);
    for (x, open) in [(319, true), (100, true), (1, true), (0, false)] {
        m.handle(Event::Pointer { x, y: 240 }, &mut Ctx { game: &mut game, assets: &assets });
        m.update(&mut Ctx { game: &mut game, assets: &assets });
        assert_eq!(m.ids().contains(&panel), open, "frame column {x}");
    }
}
