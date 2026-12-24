//! #401: a screen built by a click is opened with the game in hand.

use crate::game::Assets;
use crate::input::Event;
use crate::screen::{Ctx, Machine, ScreenId, Transition};
use crate::Game;

/// #401: `Sidebar_Button` (`0x0043AE30`) fills the supplies cart at the click.
/// **Ablated** by deleting `Screen::opened` from `SuppliesScreen`: the cart fills at the next input, from 5 grain.
#[test]
fn the_supplies_cart_is_filled_by_the_step_that_builds_the_screen() {
    let mut game = Game::new(5);
    game.selected = 1;
    game.kingdom.counties[1].grain = 123;
    let assets = Assets::placeholder();
    let mut m = Machine::new(ScreenId::Campaign);
    m.apply_in(&mut Ctx { game: &mut game, assets: &assets }, 0, Transition::Push(ScreenId::Supplies(2)));
    game.kingdom.counties[1].grain = 5;
    for event in [Event::Click { x: 308, y: 276 }, Event::Release { x: 308, y: 276 }, Event::Click { x: 336, y: 358 }] {
        m.handle(event, &mut Ctx { game: &mut game, assets: &assets });
    }
    for _ in 0..40 {
        m.update(&mut Ctx { game: &mut game, assets: &assets });
    }
    let sent = game.kingdom.campaign.units.iter().find(|(_, u)| u.kind == l2_kingdom::UnitKind::Transport);
    assert_eq!(sent.map(|(_, u)| u.troops[0]), Some(5));
}
