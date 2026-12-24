//! #132: a pointer at an edge ends the campaign map's input for the frame (`Screen_FrameInput`, `0x0042FF10`, `00420000.c:6791-6793`).

use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::Game;

fn world() -> (Game, Assets) {
    let mut g = Game::new(7);
    g.player = 1;
    g.kingdom.realms[1].in_play = true;
    g.kingdom.counties[1].owner = 1;
    g.selected = 1;
    (g, Assets::placeholder())
}

/// A right release on the map opens the information panel at x 1 and nothing at x 0, the west edge:
/// `Map_EdgeScroll` returns 1 before `Map_Click` and the panel arm (`00420000.c:6791`, `:6829`).
/// Ablation, run: drop the `Campaign` arm of `Machine::edge_ends_input` and the x 0 press opens it.
#[test]
fn a_map_press_on_the_west_edge_is_not_answered() {
    for fw in [640, 960] {
        for (x, opens) in [(1, true), (0, false)] {
            let (mut g, mut a) = world();
            a.frame_w = fw;
            let mut m = Machine::new(ScreenId::Campaign);
            let mut ctx = Ctx { game: &mut g, assets: &a };
            m.handle(Event::Pointer { x, y: 240 }, &mut ctx);
            m.handle(Event::RightClick { x, y: 240 }, &mut ctx);
            assert_eq!(matches!(m.top_id(), Some(ScreenId::Info(_))), opens, "{fw}: x {x}");
        }
    }
}

/// The message scroll's dismissal is `Msg_HandleInput` returning 1, and `Map_EdgeScroll` is not reached that
/// frame (`00420000.c:6787-6788`). Ablation, run: drop `msg_took_input` from `update_screens`.
#[test]
fn a_press_the_message_took_does_not_scroll_that_frame() {
    let (mut g, a) = world();
    let mut m = Machine::new(ScreenId::Campaign);
    l2_game::message::tell_player(&mut g, 247);
    let mut ctx = Ctx { game: &mut g, assets: &a };
    m.update(&mut ctx);
    assert_eq!(m.top_id(), Some(ScreenId::Message), "the pump opened the letter");
    m.handle(Event::Pointer { x: 0, y: 240 }, &mut ctx);
    m.handle(Event::RightClick { x: 0, y: 240 }, &mut ctx);
    assert_eq!(m.top_id(), Some(ScreenId::Campaign), "the right release dismissed it");
    m.update(&mut ctx);
    assert_eq!(ctx.game.scroll_dir, None, "the dismissing frame reaches no edge");
    m.update(&mut ctx);
    assert_eq!(ctx.game.scroll_dir, Some(l2_view::campaign::Dir::W), "the next frame does");
}
