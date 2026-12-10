//! #133: a Classic battlefield pans with W, A, S, D and the arrows; a Modern seat's first battle
//! explains its controls once.

use super::*;
use crate::game::{Assets, BattleControls, Game};
use crate::input::{Event, Key};
use crate::screen::{Machine, Screen};
use l2_view::campaign::Dir;
use l2_sim::{runner::Army, Troop};

fn game(controls: BattleControls) -> Game {
    let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
    let runner = l2_sim::runner::BattleRunner::deploy_armies(
        field,
        0x5EED,
        Army { troops: &[(Troop::Swordsmen, 12u16)], owner: 1, human: true },
        Army { troops: &[(Troop::Peasants, 8u16)], owner: 2, human: true },
    );
    let mut b = crate::battlefield::LiveBattle::new(runner, 0, 0, 0, None, 1, 1);
    b.look_at((40, 40));
    let mut game = Game::new(1);
    game.battle = Some(Box::new(b));
    game.prefs.battle_controls = controls;
    game
}

fn opened(game: &mut Game, assets: &Assets) -> BattlefieldScreen {
    let mut s = BattlefieldScreen::new();
    s.update(&mut Ctx { game, assets });
    s
}

/// Ablation: drop the arrow arm from the Classic key match and the camera stays.
#[test]
fn a_classic_battlefield_pans_with_the_arrows() {
    let (mut g, assets) = (game(BattleControls::Classic), Assets::placeholder());
    let mut s = opened(&mut g, &assets);
    let before = g.battle.as_deref().unwrap().cam;
    s.handle(Event::KeyDown(Key::Right), &mut Ctx { game: &mut g, assets: &assets });
    assert_eq!(g.battle.as_deref().unwrap().cam, (before.0 + 1, before.1));
}

/// Ablation: `map_on_top || classic_field` as `map_on_top` in `Machine::scroll_dir`.
#[test]
fn wasd_pans_a_classic_battlefield_and_leaves_a_modern_ones_a_and_s_alone() {
    let assets = Assets::placeholder();
    for (controls, want) in [(BattleControls::Classic, Some(Dir::W)), (BattleControls::Modern, None)] {
        let mut g = game(controls);
        g.prefs.tip_screens = false;
        g.battle.as_deref_mut().unwrap().latch_controls(controls);
        let mut m = Machine::new(ScreenId::Battlefield);
        m.hold_pan_key('A', true);
        assert_eq!(m.scroll_dir(&g, assets.frame_w), want, "{controls:?}");
    }
}

/// Ablation: `!p.modern_tip_seen` in `modern_tip::take` and the second battle shows it again.
#[test]
fn the_modern_tip_shows_once_and_its_click_gives_no_order() {
    let assets = Assets::placeholder();
    let mut g = game(BattleControls::Modern);
    let mut s = opened(&mut g, &assets);
    assert_eq!(s.modern_tip, Some(true));
    assert!(g.prefs.modern_tip_seen);
    let (x, y) = (0x100, 0x100);
    let mut ctx = Ctx { game: &mut g, assets: &assets };
    for e in [Event::Pointer { x, y }, Event::Click { x, y }, Event::Release { x, y }] {
        s.handle(e, &mut ctx);
    }
    assert_eq!(s.modern_tip, Some(false));
    assert!(g.battle.as_deref().unwrap().outbox.is_empty(), "the click was the tip's");
    let again = opened(&mut g, &assets);
    assert_eq!(again.modern_tip, Some(false));
}

/// Ablation: `!p.tip_screens` in `modern_tip::take`.
#[test]
fn no_tip_without_tip_screens_or_in_a_classic_battle() {
    let assets = Assets::placeholder();
    let mut g = game(BattleControls::Modern);
    g.prefs.tip_screens = false;
    assert_eq!(opened(&mut g, &assets).modern_tip, Some(false));
    let mut g = game(BattleControls::Classic);
    assert_eq!(opened(&mut g, &assets).modern_tip, Some(false));
}
