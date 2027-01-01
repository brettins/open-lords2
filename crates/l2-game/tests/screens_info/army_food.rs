use super::*;
use l2_game::screens::info::{InfoScreen, Target};
use l2_kingdom::unit::{Unit, UnitKind};

fn panel(game: &mut Game, assets: &Assets, id: usize) -> Vec<u8> {
    let canvas = draw(&mut InfoScreen::new(Target::Unit(id)), game, assets);
    (0..480).flat_map(|y| (0..640).map(move |x| (x, y))).map(|(x, y)| canvas.at(x, y)).collect()
}

/// B349, C429. The line changes only for an army `Army_Starve` (`0x004ACE5E`) would not feed.
/// Ablations: the switch, the owner test, the `!county_feeds(..)` test in `painters/unit.rs`, `STARVING` for its colour.
#[test]
fn the_army_panel_says_in_red_when_the_county_cannot_feed_the_men() {
    let (mut game, assets) = world!();
    let me = game.player;
    let owner = |game: &Game, i: usize| game.kingdom.counties[i].owner;
    let n = game.kingdom.county_count;
    let own = (1..=n).find(|&i| owner(&game, i) == me).expect("a county of the player's");
    let other = (1..=n).find(|&i| owner(&game, i) != me && owner(&game, i) != 0).expect("another lord's county");
    game.kingdom.options.armies_eat = true;
    for county in [own, other] {
        let mut u = Unit::new(UnitKind::Army, me, 10, 10);
        (u.county, u.men, u.troops[0]) = (county as u8, 60, 60);
        let id = game.kingdom.campaign.units.spawn(u).expect("a free slot");
        let red = l2_game::screens::info::STARVING;
        let mut set = |food: i32, fixed: bool, owner: u8, eat: bool| {
            let c = &mut game.kingdom.counties[county];
            (c.herd, c.herd_available, c.grain, c.grain_available) = (0, 0, food, food);
            game.kingdom.options.armies_eat = eat;
            game.kingdom.campaign.units.get_mut(id).unwrap().owner = owner;
            game.presentation_quirks.army_panel_says_when_food_is_short = fixed;
            panel(&mut game, &assets, id)
        };
        // A sack feeds 6 (`g_foodPerSack`), and 60 men are fed only by more than 60: `menTotal < Food_Available`.
        let fed = set(11, true, me, true);
        assert!(!fed.contains(&red), "county {county}: 66 feeds 60 men");
        assert_eq!(fed, set(11, false, me, true));
        assert!(set(10, true, me, true).contains(&red), "county {county}: 60 does not");
        assert_eq!(set(0, false, me, true), fed, "Classic says the same with no food");
        assert!(!set(0, true, me, false).contains(&red), "Army foraging off");
        let enemy = (1..=4u8).find(|&o| o != me).unwrap();
        assert_eq!(set(0, true, enemy, true), set(0, false, enemy, true), "another lord's army");
        game.kingdom.campaign.units.remove(id);
    }
}
