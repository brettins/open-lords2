//! #355: Escape over a panel is not a pointer event.

use crate::game::Assets;
use crate::input::{Event, Key};
use crate::screen::{Ctx, Machine, ScreenId};
use crate::Game;

/// **Ablated** by deleting the `stands_for_right_click` arm of the pointer match in `Machine::handle_event`:
/// the pointer left at the west edge comes back and the map scrolls.
#[test]
fn escape_over_a_panel_does_not_bring_back_a_pointer_that_left() {
    let mut game = Game::new(5);
    game.presentation_quirks.escape_closes_what_is_open = true;
    let assets = Assets::placeholder();
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::About);
    for event in [Event::Pointer { x: 0, y: 100 }, Event::PointerLeft, Event::KeyDown(Key::Escape)] {
        m.handle(event, &mut Ctx { game: &mut game, assets: &assets });
    }
    assert_eq!(m.ids(), vec![ScreenId::Campaign], "the panel closed");
    assert_eq!(m.scroll_dir(&game, 640), None);
}

/// C474. Ablation: `keep_on_top(ScreenId::Leave, false)` in `keep_halt_on_top`.
#[test]
fn the_leave_box_goes_when_the_network_game_stops() {
    let mut m = Machine::new(ScreenId::Campaign);
    m.push(ScreenId::Leave);
    let mut game = crate::game::Game::new(1);
    for (r, human) in [(1, true), (2, false)] {
        (game.kingdom.realms[r].in_play, game.kingdom.realms[r].is_human) = (true, human);
    }
    (game.net.lockstep, game.net.halted) = (true, Some("Richard left.".into()));
    m.keep_halt_on_top(&game);
    assert_eq!(m.ids(), [ScreenId::Campaign, ScreenId::NetHalt]);
}
