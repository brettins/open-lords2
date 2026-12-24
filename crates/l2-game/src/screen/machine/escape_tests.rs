//! #355: the right-click Escape stands for over a panel is not a pointer move.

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
