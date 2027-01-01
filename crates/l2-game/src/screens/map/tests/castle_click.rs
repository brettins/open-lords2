use super::super::*;
use super::picking::castle_world;

/// C454: opening changes nothing in the county. Ablation: the `castle_opens` arm of `click_pick`.
#[test]
fn a_click_on_your_castle_opens_its_panel_or_in_classic_flips_the_switch() {
    let assets = crate::game::Assets::placeholder();
    let click = |opens: bool, work: u8, on: bool| {
        let mut game = castle_world();
        game.select(1);
        game.prefs.castle_opens = opens;
        (game.kingdom.counties[1].castle_degraded, game.kingdom.counties[1].castle_switch) = (work, on);
        let p = Pick::resolve(&game, l2_kingdom::map::index(11, 11));
        let panel = ScreenId::Info(crate::screens::info::Target::Tile(l2_kingdom::map::index(10, 10)));
        let t = MapScreen::new().click_pick(&mut Ctx { game: &mut game, assets: &assets }, p, (0, 0));
        (matches!(t, Transition::Push(id) if id == panel), game.kingdom.counties[1].castle_switch)
    };
    for work in [0, 1, 2] {
        for on in [false, true] {
            assert_eq!(click(true, work, on), (true, on), "opens: work {work}, switch {on}");
            assert_eq!(click(false, work, on), (false, !on), "the original: work {work}, switch {on}");
        }
    }
}

/// C454: the other sites keep `Industry_ToggleFromMap` (`0x0043D309`). Ablation: `Some(what)` in the arm's pattern.
#[test]
fn a_click_on_a_forest_still_switches_forestry() {
    let assets = crate::game::Assets::placeholder();
    let mut game = castle_world();
    game.select(1);
    game.prefs.castle_opens = true;
    let t = l2_kingdom::map::index(20, 20);
    (game.kingdom.campaign.map.flags[t], game.kingdom.campaign.map.terrain[t]) = (l2_kingdom::map::flags::SETTLEMENT, 10);
    let before = game.kingdom.counties[1].industry[0].enabled;
    let p = Pick::resolve(&game, t);
    let went = MapScreen::new().click_pick(&mut Ctx { game: &mut game, assets: &assets }, p, (0, 0));
    assert!(matches!(went, Transition::Stay));
    assert_eq!(game.kingdom.counties[1].industry[0].enabled, !before);
}
