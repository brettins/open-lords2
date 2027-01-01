use l2_game::input::Event;
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::screens::map::END_TURN_BUTTON;

use super::{ai_turns_over, army, world};

/// `Msg_Pump` (`0x00472E46`) pulls nothing on the fade's `g_screenId` `0x23` and `0x24`, so the
/// season's letter opens on the map after it [V]. C428. Ablation: `self.fade().is_none()` in `pump_messages`.
#[test]
fn a_season_letter_waits_for_the_fade_and_then_stops_the_turn() {
    let a = l2_game::game::Assets::placeholder();
    let mut g = world();
    army(&mut g, 1, 1, 400);
    g.kingdom.realms[1].gold = 0;
    ai_turns_over(&mut g);
    let mut m = Machine::new(ScreenId::Campaign);
    m.handle(END_TURN_BUTTON.click(), &mut Ctx { game: &mut g, assets: &a });

    let mut faded = 0;
    for _ in 0..2_000 {
        m.update(&mut Ctx { game: &mut g, assets: &a });
        if m.top_id() == Some(ScreenId::Message) {
            break;
        }
        if m.fade().is_some() {
            faded += 1;
            // A right release closes an open letter: `Msg_HandleInput` (`0x0047685D`) [V].
            m.handle(Event::RightClick { x: 200, y: 200 }, &mut Ctx { game: &mut g, assets: &a });
        }
    }
    assert_eq!(faded, i32::from(l2_view::fade::PHASES), "the whole fade shows before the letter");
    assert_eq!(g.messages.open().map(|r| r.group), Some(0x10E));

    let phase = g.kingdom.turn.phase;
    for _ in 0..200 {
        m.update(&mut Ctx { game: &mut g, assets: &a });
    }
    assert_eq!((m.top_id(), g.kingdom.turn.phase), (Some(ScreenId::Message), phase), "the open letter holds the turn: FUN_004BB978 (0x004BB978)");
}
