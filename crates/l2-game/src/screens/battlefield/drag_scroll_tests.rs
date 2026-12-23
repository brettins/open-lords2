//! #212, #374: the drag box (0x2A) and the outcome banner (0x2B) are screens `Screen_FrameInput` never edge-scrolls.

use super::modern_screen_tests::game;
use super::*;
use crate::battlefield::{Mode, VIEW};
use crate::game::{Assets, BattleControls};
use crate::input::Event;
use crate::screen::Screen;

/// Ablation, run: `|| live.mode == Mode::Drag` in `update`'s `edge` lets the held box scroll the view.
#[test]
fn a_drag_box_held_at_the_edge_does_not_scroll_the_view() {
    for controls in [BattleControls::Classic, BattleControls::Modern] {
        let (mut g, assets) = (game(controls), Assets::placeholder());
        let mut s = BattlefieldScreen::new();
        g.battle.as_deref_mut().expect("a battle").cam = (30, 30);
        let (x, y) = (VIEW.x + 40, VIEW.y + 40);
        for e in [Event::Pointer { x, y }, Event::Click { x, y }, Event::Pointer { x: x + 40, y: y + 40 }] {
            s.handle(e, &mut Ctx { game: &mut g, assets: &assets });
        }
        assert_eq!(g.battle.as_deref().expect("a battle").mode, Mode::Drag, "{controls:?}");
        g.scroll_dir = Some(l2_view::campaign::Dir::W);
        for _ in 0..40 {
            s.update(&mut Ctx { game: &mut g, assets: &assets });
        }
        assert_eq!(g.battle.as_deref().expect("a battle").cam, (30, 30), "{controls:?}: the box moved the view");
        s.handle(Event::Release { x: x + 40, y: y + 40 }, &mut Ctx { game: &mut g, assets: &assets });
        for _ in 0..40 {
            s.update(&mut Ctx { game: &mut g, assets: &assets });
        }
        assert!(g.battle.as_deref().expect("a battle").cam.0 < 30, "{controls:?}: released, the edge scrolls again");
    }
}

/// #374: the banner is screen 0x2B, whose `Screen_FrameInput` arm (`00420000.c:7439`) never calls `Map_EdgeScroll`.
/// Ablation, run: `| Mode::Outcome` in `update`'s `edge` lets the pointer at the edge scroll the view under the banner.
#[test]
fn the_outcome_banner_held_at_the_edge_does_not_scroll_the_view() {
    for controls in [BattleControls::Classic, BattleControls::Modern] {
        let (mut g, assets) = (game(controls), Assets::placeholder());
        let mut s = BattlefieldScreen::new();
        let b = g.battle.as_deref_mut().expect("a battle");
        b.cam = (30, 30);
        b.mode = Mode::Outcome;
        g.scroll_dir = Some(l2_view::campaign::Dir::W);
        for _ in 0..40 {
            s.update(&mut Ctx { game: &mut g, assets: &assets });
        }
        assert_eq!(g.battle.as_deref().expect("a battle").cam, (30, 30), "{controls:?}: the banner let the view scroll");
    }
}
