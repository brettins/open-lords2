//! #238: the supplies screen fills its cart from the selected county on its first input, drawn or not.
//! #401: and at the sidebar click, before any input.

use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::screen::{Ctx, Machine, Screen, ScreenId};
use l2_game::screens::map::SIDEBAR_BUTTONS;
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

/// `Sidebar_Button` (`0x0043AE30`) fills the cart in the click's own arm [V].
/// **Ablated** by emptying `SuppliesScreen::opened`, or by `Machine::handle_event` calling `apply_at` for `apply_in`:
/// the selection moved after the click is read, and county 2's grain goes to county 1.
#[test]
fn a_county_selected_after_the_sidebar_click_is_not_the_one_supplied_from() {
    let mut game = Game::new(4);
    game.kingdom.set_county_count(2);
    l2_testkit::chain_neighbours!(game.kingdom);
    for id in 1..=2usize {
        game.kingdom.counties[id].owner = 1;
        game.kingdom.counties[id].grain = 5_000;
    }
    game.kingdom.realms[1].in_play = true;
    game.kingdom.realms[1].is_human = true;
    game.player = 1;
    game.selected = 1;
    let assets = Assets::placeholder();
    let mut m = Machine::new(ScreenId::Campaign);
    let r = SIDEBAR_BUTTONS[2].rect();
    m.handle(Event::Click { x: r.x + r.w / 2, y: r.y + r.h / 2 }, &mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(m.top_id(), Some(ScreenId::Supplies(1)));
    game.selected = 2;
    for event in [Event::Click { x: 308, y: 276 }, Event::Release { x: 308, y: 276 }, Event::Click { x: 336, y: 358 }] {
        m.handle(event, &mut Ctx { game: &mut game, assets: &assets });
    }
    for _ in 0..40 {
        m.update(&mut Ctx { game: &mut game, assets: &assets });
    }
    assert_eq!(game.kingdom.counties[2].grain, 5_000);
    assert_eq!(game.kingdom.counties[1].grain, 5_000);
}
