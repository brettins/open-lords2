//! C272: the battlefield screen hands a Modern seat's events to the Modern scheme and a Classic
//! seat's to the original's arms.

use super::*;
use crate::battlefield::BattleOp;
use crate::game::{BattleControls, Game};
use crate::input::{Event, Key};
use crate::screen::Screen;
use l2_sim::{runner::Army, Troop};

const ME: u8 = 1;

pub(super) fn game(controls: BattleControls) -> Game {
    let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
    let runner = l2_sim::runner::BattleRunner::deploy_armies(
        field,
        0x5EED,
        Army { troops: &[(Troop::Swordsmen, 12u16)], owner: ME, human: true },
        Army { troops: &[(Troop::Peasants, 8u16)], owner: 2, human: true },
    );
    let mut b = crate::battlefield::LiveBattle::new(runner, 0, 0, 0, None, ME, ME);
    b.paused = false;
    let mut game = Game::new(1);
    game.battle = Some(Box::new(b));
    game.prefs.battle_controls = controls;
    game
}

/// The pixel of one of my men, with the camera on him.
pub(super) fn man(game: &mut Game) -> (i32, i32) {
    let b = game.battle.as_deref_mut().expect("a battle");
    let f = (0..b.runner.fighters.len())
        .find(|&f| b.runner.sim.figures[b.runner.fighters[f].sim].owner == ME)
        .expect("a man");
    let (x, y) = (b.runner.fighters[f].x, b.runner.fighters[f].y);
    b.look_at((x, y));
    (
        crate::battlefield::VIEW.x + (x as i32 - b.cam.0) * crate::battlefield::TILE + 16,
        crate::battlefield::VIEW.y + (y as i32 - b.cam.1) * crate::battlefield::TILE + 16,
    )
}

fn feed(s: &mut BattlefieldScreen, game: &mut Game, events: &[Event]) {
    let assets = crate::game::Assets::placeholder();
    for &e in events {
        s.handle(e, &mut Ctx { game: &mut *game, assets: &assets });
    }
}

/// Ablate `live.is_modern()` in the `Event::Click`/`Event::Release` arms: the Modern seat's click
/// takes the original's path and sets `figure.selected`.
#[test]
fn a_modern_seats_click_holds_a_man_on_the_seat_and_a_classic_seats_selects_figures() {
    for modern in [true, false] {
        let mut g = game(if modern { BattleControls::Modern } else { BattleControls::Classic });
        let mut s = BattlefieldScreen::new();
        s.update(&mut Ctx { game: &mut g, assets: &crate::game::Assets::placeholder() });
        let (x, y) = man(&mut g);
        feed(&mut s, &mut g, &[Event::Pointer { x, y }, Event::Click { x, y }, Event::Release { x, y }]);
        let b = g.battle.as_deref().expect("a battle");
        let figures_selected = b.runner.sim.figures.iter().any(|f| f.selected != 0);
        assert_eq!(b.sel.len(), usize::from(modern), "modern {modern}");
        assert_eq!(figures_selected, !modern, "modern {modern}");
    }
}

/// Ablate the `_ if live.is_modern() => live.m_key` arm: `S` falls through and nothing is sent.
#[test]
fn a_modern_seats_keys_and_right_click_send_commands_even_paused() {
    let mut g = game(BattleControls::Modern);
    g.battle.as_deref_mut().expect("a battle").paused = true;
    let mut s = BattlefieldScreen::new();
    s.update(&mut Ctx { game: &mut g, assets: &crate::game::Assets::placeholder() });
    let (x, y) = man(&mut g);
    feed(&mut s, &mut g, &[Event::Pointer { x, y }, Event::Click { x, y }, Event::Release { x, y }]);
    let man = g.battle.as_deref().expect("a battle").sel[0];
    g.battle.as_deref_mut().expect("a battle").deferred = true;
    let (tx, ty) = (x + 3 * 32, y);
    feed(&mut s, &mut g, &[Event::Pointer { x: tx, y: ty }, Event::RightClick { x: tx, y: ty }, Event::KeyDown(Key::Char('S'))]);
    let b = g.battle.as_deref().expect("a battle");
    let verbs: Vec<_> = b
        .outbox
        .iter()
        .filter_map(|o| match o {
            BattleOp::Command { verb, men, .. } if men == &vec![man] => Some(*verb),
            _ => None,
        })
        .collect();
    assert_eq!(verbs, vec![crate::battlefield::Verb::Move, crate::battlefield::Verb::Stop]);
}


/// #91: a box dragged from the field onto the side panel goes on over it and its release commits
/// it, in both schemes: `0x0042FF10/drag-leaves-field` is behind `Battle_DragSelect`, which holds a box.
/// Ablation, run: drop `!held` from the `Event::Pointer` arm and both schemes lose the box.
#[test]
fn a_box_dragged_onto_the_panel_keeps_its_men_in_both_schemes() {
    for modern in [true, false] {
        let mut g = game(if modern { BattleControls::Modern } else { BattleControls::Classic });
        let mut s = BattlefieldScreen::new();
        s.update(&mut Ctx { game: &mut g, assets: &crate::game::Assets::placeholder() });
        let (x, y) = man(&mut g);
        let (x0, y0) = (x - 14, y - 14);
        feed(&mut s, &mut g, &[
            Event::Pointer { x: x0, y: y0 },
            Event::Click { x: x0, y: y0 },
            Event::Pointer { x: x0 + 40, y: y0 + 40 },
            Event::Pointer { x: 520, y: y + 60 },
            Event::Release { x: 520, y: y + 60 },
        ]);
        let b = g.battle.as_deref().expect("a battle");
        let held = if modern { b.sel.len() } else { b.runner.sim.figures.iter().filter(|f| f.selected != 0).count() };
        assert!(held > 0, "modern {modern}: the box's men are held");
    }
}

/// Ablate `m_click_banner` in the `Event::DoubleClick` arm: the second of two quick clicks is lost.
/// Ablate `mode == Mode::Field` there: the icon answers behind the outcome box.
#[test]
fn two_quick_shift_clicks_on_an_icon_drop_two_men() {
    let mut g = game(BattleControls::Modern);
    let mut s = BattlefieldScreen::new();
    s.update(&mut Ctx { game: &mut g, assets: &crate::game::Assets::placeholder() });
    let b = g.battle.as_deref_mut().expect("a battle");
    b.select_all();
    let icons = b.banner_tiles().len();
    assert!(icons >= 2, "{icons} men");
    let r = b.banner_layout(icons).rect(0);
    let (x, y) = (r.x + 4, r.y + 4);
    let assets = crate::game::Assets::placeholder();
    g.shift_held = true;
    let mut ctx = Ctx { game: &mut g, assets: &assets };
    s.handle(Event::Click { x, y }, &mut ctx);
    s.handle(Event::DoubleClick { x, y }, &mut ctx);
    let b = g.battle.as_deref_mut().expect("a battle");
    assert_eq!(b.banner_tiles().len(), icons - 2);
    b.select_all();
    b.mode = crate::battlefield::Mode::Outcome;
    s.handle(Event::DoubleClick { x, y }, &mut Ctx { game: &mut g, assets: &assets });
    assert_eq!(g.battle.as_deref().expect("a battle").banner_tiles().len(), icons);
}

/// #650: a battle opens under a mouse that has not moved. Ablate `self.pointer_in = true` in `point_at`: the press
/// picks nobody and the right click orders nobody, however often it is repeated.
#[test]
fn a_press_with_no_pointer_move_before_it_picks_a_man_and_orders_him() {
    for modern in [true, false] {
        let mut g = game(if modern { BattleControls::Modern } else { BattleControls::Classic });
        let mut s = BattlefieldScreen::new();
        s.update(&mut Ctx { game: &mut g, assets: &crate::game::Assets::placeholder() });
        let (x, y) = man(&mut g);
        feed(&mut s, &mut g, &[Event::Click { x, y }, Event::Release { x, y }]);
        let held = g.battle.as_deref().expect("a battle").picked_fighters();
        assert_eq!(held.len(), 1, "modern {modern}");
        if modern {
            let b = g.battle.as_deref_mut().expect("a battle");
            (b.pointer_in, b.hover) = (false, Default::default());
            let unit = b.runner.unit_of(held[0]);
            let (ux, uy) = (b.runner.units.get(unit).target_x, b.runner.units.get(unit).target_y);
            feed(&mut s, &mut g, &[Event::RightClick { x: x + 96, y }]);
            let b = g.battle.as_deref().expect("a battle");
            let u = b.runner.units.get(b.runner.unit_of(held[0]));
            assert_ne!((u.target_x, u.target_y), (ux, uy));
        }
    }
}
