use super::Target;
use crate::input::Event;
use crate::screen::{Ctx, Machine, ScreenId};
use crate::{Game, game::Assets};
use l2_view::campaign::{Dir, NEAR};

fn open_over_the_map(fw: i32, speed: i32) -> (Game, Assets, Machine) {
    let mut game = Game::new(0x7195);
    game.player = 1;
    game.prefs.tip_screens = false;
    game.prefs.scroll_speed = speed;
    game.kingdom.set_county_count(6);
    l2_testkit::chain_neighbours!(game.kingdom);
    game.kingdom.counties[1].owner = 1;
    game.selected = 1;
    let mut assets = Assets::placeholder();
    assets.frame_w = fw;
    let mut m = Machine::new(ScreenId::Campaign);
    m.update(&mut Ctx { game: &mut game, assets: &assets });
    (game, assets, m)
}

/// #128: `Map_EdgeScroll` (`0x00432221`) steps the map before the 0x04 arm closes the panel [V]. Ablation,
/// run: drop `under.edge_step(ctx)` in `Machine::update_screens` and the view row fails.
#[test]
fn the_panel_closing_at_the_edge_steps_the_map_that_frame() {
    for fw in [640, 960] {
        let (mut game, assets, mut m) = open_over_the_map(fw, 60);
        let before = m.campaign_view().expect("the map is up");
        let zoom = NEAR.widened(crate::screen::Frame::wide_origin(fw));
        let want = before.scrolled(Dir::W, &zoom);
        assert!(want.is_some(), "frame {fw}: the map can step west from {before:?}");
        m.push(ScreenId::Info(Target::Tile(0)));
        m.handle(Event::Pointer { x: 0, y: 240 }, &mut Ctx { game: &mut game, assets: &assets });
        m.update(&mut Ctx { game: &mut game, assets: &assets });
        assert_eq!(game.scroll_dir, Some(Dir::W), "frame {fw}");
        assert_eq!(m.top_id(), Some(ScreenId::Campaign), "frame {fw}: the panel has gone");
        assert_eq!(m.campaign_view(), want, "frame {fw}: one step west on the closing frame");
    }
}

/// #128: `Map_ScrollThrottle` (`0x004BBBE3`) says 0 at speed 0, so the step is put back and the panel closes
/// all the same [V]. Ablation, run: drop `every != u32::MAX` in `scroll_tick` and this fails.
#[test]
fn a_throttled_step_still_closes_the_panel_and_leaves_the_map() {
    let (mut game, assets, mut m) = open_over_the_map(640, 0);
    let before = m.campaign_view();
    m.push(ScreenId::Info(Target::Tile(0)));
    m.handle(Event::Pointer { x: 0, y: 240 }, &mut Ctx { game: &mut game, assets: &assets });
    m.update(&mut Ctx { game: &mut game, assets: &assets });
    assert_eq!(m.top_id(), Some(ScreenId::Campaign), "the panel has gone");
    assert_eq!(m.campaign_view(), before, "no step at speed 0");
}
