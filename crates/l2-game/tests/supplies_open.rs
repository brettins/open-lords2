//! #238: the supplies screen fills its cart from the selected county on its first input, drawn or not.

use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::screen::{Ctx, Screen};
use l2_game::screens::supplies::{Cart, SuppliesScreen};
use l2_game::Game;

fn game() -> Game {
    let mut game = Game::new(1);
    game.selected = 1;
    let county = &mut game.kingdom.counties[1];
    county.grain = 123;
    county.herd = 45;
    game
}

/// Red on ablation of `self.open(ctx)` in `update`.
#[test]
fn a_tick_before_the_first_draw_finds_the_cart_filled() {
    let (mut game, assets) = (game(), Assets::placeholder());
    let mut screen = SuppliesScreen::new(0);
    screen.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(screen.cart(), Cart::open(123, 45));
    assert_eq!(screen.destination(), 1, "no destination yet reads as the selected county");
}

/// Red on ablation of `self.open(ctx)` in `handle`.
#[test]
fn a_click_before_the_first_draw_finds_the_cart_filled() {
    let (mut game, assets) = (game(), Assets::placeholder());
    let mut screen = SuppliesScreen::new(0);
    screen.handle(Event::Click { x: 0, y: 0 }, &mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(screen.cart(), Cart::open(123, 45));
}
