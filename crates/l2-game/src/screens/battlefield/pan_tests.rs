//! #169, C307: the view's outline on the overview and the held press that moves the view.

use super::*;
use crate::battlefield::{view_box, BattleOp, LiveBattle, Verb, OVERVIEW};
use crate::game::{Assets, BattleControls, Game};
use crate::input::{Event, Key, Rect};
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
    let mut b = LiveBattle::new(runner, 0, 0, 0, None, ME, ME);
    b.paused = false;
    let mut game = Game::new(1);
    game.battle = Some(Box::new(b));
    game.prefs.battle_controls = controls;
    game
}

pub(super) fn feed(s: &mut BattlefieldScreen, game: &mut Game, events: &[Event]) {
    let assets = Assets::placeholder();
    for &e in events {
        s.handle(e, &mut Ctx { game: &mut *game, assets: &assets });
    }
}

pub(super) fn live(g: &mut Game) -> &mut LiveBattle {
    g.battle.as_deref_mut().expect("a battle")
}

/// The overview pixel of a cell's first corner.
fn px(cell: (i32, i32)) -> (i32, i32) {
    (OVERVIEW.x + cell.0 * 2, OVERVIEW.y + cell.1 * 2)
}

pub(super) fn press(cell: (i32, i32)) -> Event {
    let (x, y) = px(cell);
    Event::Click { x, y }
}

fn to(cell: (i32, i32)) -> Event {
    let (x, y) = px(cell);
    Event::Pointer { x, y }
}

/// One of my men held, by a click on him; the battle then queues what it sends.
pub(super) fn hold_a_man(s: &mut BattlefieldScreen, g: &mut Game) {
    let b = live(g);
    let f = (0..b.runner.fighters.len()).find(|&f| b.is_mine(f)).expect("a man");
    let (cx, cy) = (b.runner.fighters[f].x, b.runner.fighters[f].y);
    b.look_at((cx, cy));
    let x = crate::battlefield::VIEW.x + (cx as i32 - b.cam.0) * crate::battlefield::TILE + 16;
    let y = crate::battlefield::VIEW.y + (cy as i32 - b.cam.1) * crate::battlefield::TILE + 16;
    feed(s, g, &[Event::Pointer { x, y }, Event::Click { x, y }, Event::Release { x, y }]);
    assert_eq!(live(g).picked_count(), 1, "a man is held");
    live(g).deferred = true;
}

/// Ablation, run: `view_box` without `w.first()` starts the 960 box at the camera's column;
/// without `first_row()` the zoomed box starts at the camera's row; without the clamp the
/// 2560 zoomed box leaves the panel.
#[test]
fn the_box_is_the_cells_the_view_draws_at_640_wide_and_zoomed() {
    let at = |fw: i32, far: bool, cam: (i32, i32)| {
        let mut g = game(BattleControls::Modern);
        let b = live(&mut g);
        b.fit(fw, l2_view::fine::Ratio::zoomed(1 + far as u32));
        b.cam = cam;
        b.clamp_cam();
        view_box(b.camera_at(fw, l2_view::fine::Ratio::zoomed(1 + far as u32)))
    };
    let (ox, oy) = (OVERVIEW.x, OVERVIEW.y);
    assert_eq!(at(640, false, (30, 30)), Rect::new(ox + 60, oy + 60, 30, 28), "15 x 14 cells");
    assert_eq!(at(960, false, (30, 30)), Rect::new(ox + 50, oy + 60, 50, 30), "25 columns, five left of the camera's, 14 rows and the part-row (#213)");
    assert_eq!(at(640, true, (30, 30)), Rect::new(ox + 44, oy + 46, 60, 56), "30 x 28 cells round the window");
    assert_eq!(at(640, false, (-9, -9)), Rect::new(ox, oy, 30, 28), "the field's corner");
    assert_eq!(at(640, false, (99, 99)), Rect::new(ox + 130, oy + 132, 30, 28), "the far corner");
    for (fw, far) in [(960, false), (640, true), (960, true)] {
        let mut g = game(BattleControls::Modern);
        let b = live(&mut g);
        b.fit(fw, l2_view::fine::Ratio::zoomed(1 + far as u32));
        b.pan = true;
        let (x, y) = px((40, 40));
        b.pan_to(x, y);
        let r = view_box(b.camera_at(fw, l2_view::fine::Ratio::zoomed(1 + far as u32)));
        assert!((r.x + r.w / 2 - x).abs() <= 2 && (r.y + r.h / 2 - y).abs() <= 2, "{fw} {far}: {r:?} round ({x}, {y})");
    }
    let all = at(2560, true, (30, 30));
    assert_eq!((all.x, all.w), (ox, OVERVIEW.w), "wider than the field: the whole panel across");
    for (fw, far) in [(640, false), (853, false), (960, true), (1706, true), (2560, false)] {
        for cam in [(0, 0), (30, 30), (79, 79)] {
            let r = at(fw, far, cam);
            assert!(r.x >= ox && r.y >= oy && r.x + r.w <= ox + OVERVIEW.w && r.y + r.h <= oy + OVERVIEW.h, "{fw} {far} {cam:?}: {r:?}");
        }
    }
}

/// Ablation, run: the `minimap_view_on()` test in `draw` paints the outline for a Classic seat.
#[test]
fn the_outline_is_drawn_for_a_modern_seat_and_not_for_a_classic_one_until_asked() {
    let shot = |controls, choice: Option<bool>| {
        let mut g = game(controls);
        g.prefs.minimap_view = choice;
        live(&mut g).cam = (30, 30);
        let assets = Assets::placeholder();
        let mut s = BattlefieldScreen::new();
        let mut c = l2_view::Canvas::screen();
        s.draw(&Ctx { game: &mut g, assets: &assets }, &mut c);
        c
    };
    let (plain, boxed) = (shot(BattleControls::Classic, None), shot(BattleControls::Modern, None));
    let r = view_box(l2_view::scene::Wide::NONE.camera(30, 30));
    let mut changed = 0;
    for y in 0..480 {
        for x in 0..640 {
            let edge = (x == r.x || x == r.x + r.w - 1) && (r.y..r.y + r.h).contains(&y)
                || (y == r.y || y == r.y + r.h - 1) && (r.x..r.x + r.w).contains(&x);
            if edge {
                assert_eq!(boxed.at(x as usize, y as usize), 0x20, "({x}, {y})");
            } else {
                assert_eq!(boxed.at(x as usize, y as usize), plain.at(x as usize, y as usize), "({x}, {y})");
            }
            changed += usize::from(edge);
        }
    }
    assert_eq!(changed, 2 * (30 + 28) - 4, "one pixel wide");
    assert_ne!(plain.at(r.x as usize, r.y as usize), 0x20, "Classic, unset: nothing is drawn");
    assert_eq!(shot(BattleControls::Classic, Some(true)).pixels, boxed.pixels, "Classic, switched on");
    assert_eq!(shot(BattleControls::Modern, Some(false)).pixels, plain.pixels, "Modern, switched off");
}

/// Ablation, run: no `live.pan_to` in the `Pointer` arm leaves the view where the press put it;
/// `pan_to` without the clamp to the field's cells wraps a pointer left of the panel to cell 215.
#[test]
fn a_held_press_moves_the_view_with_the_pointer_and_past_the_panels_edge() {
    let mut g = game(BattleControls::Modern);
    let mut s = BattlefieldScreen::new();
    feed(&mut s, &mut g, &[press((20, 20))]);
    assert_eq!(live(&mut g).cam, (13, 13), "the press looks, as it did");
    feed(&mut s, &mut g, &[to((50, 40))]);
    assert_eq!(live(&mut g).cam, (43, 33));
    let b = live(&mut g);
    let r = view_box(b.camera_at(640, l2_view::fine::Ratio::ONE));
    let (x, y) = px((50, 40));
    assert!((r.x + r.w / 2 - x).abs() <= 2 && (r.y + r.h / 2 - y).abs() <= 2, "the box's middle is under the pointer: {r:?}");
    feed(&mut s, &mut g, &[Event::Pointer { x: 100, y: 470 }]);
    assert_eq!(live(&mut g).cam, (0, 66), "off the panel: the nearest cell, stopped at the field's edges");
    feed(&mut s, &mut g, &[Event::Pointer { x: 639, y: 0 }]);
    assert_eq!(live(&mut g).cam, (65, 0));
    feed(&mut s, &mut g, &[Event::Release { x: 639, y: 0 }, to((10, 10))]);
    assert_eq!(live(&mut g).cam, (65, 0), "released, the pointer no longer moves it");
}

/// Ablation, run: without `take(&mut live.pan)` in `Release` a Classic seat's release over the
/// field is `Battle_OrderClicked`'s order; without the `live.pan` return in `RightClick` a
/// Modern seat's right click over the panel is a move.
#[test]
fn a_drag_sends_nothing_in_either_scheme() {
    for controls in [BattleControls::Modern, BattleControls::Classic] {
        let mut g = game(controls);
        g.prefs.minimap_view = Some(true);
        let mut s = BattlefieldScreen::new();
        hold_a_man(&mut s, &mut g);
        // Classic orders from the panel while men are held and the battle runs; paused, it looks.
        live(&mut g).paused = controls == BattleControls::Classic;
        let (fx, fy) = (200, 240);
        let (rx, ry) = px((40, 40));
        feed(&mut s, &mut g, &[press((20, 20)), to((40, 40)), Event::RightClick { x: rx, y: ry }]);
        assert!(live(&mut g).pan, "{controls:?}");
        // Running again, a Classic release over the field would be an order.
        live(&mut g).paused = false;
        feed(&mut s, &mut g, &[Event::Pointer { x: fx, y: fy }, Event::Release { x: fx, y: fy }]);
        let b = live(&mut g);
        assert!(b.outbox.is_empty(), "{controls:?}: {:?}", b.outbox);
        assert!(!b.pan && b.picked_count() == 1, "{controls:?}: the men are still held");
    }
}

/// Ablation, run: `overview_looks` without `is_armed()` lets the armed press's pointer move the view.
#[test]
fn modern_click_armed_click_and_right_click_do_what_they_did() {
    let mut g = game(BattleControls::Modern);
    let mut s = BattlefieldScreen::new();
    hold_a_man(&mut s, &mut g);
    let (x, y) = px((20, 20));
    feed(&mut s, &mut g, &[press((20, 20)), Event::Release { x, y }]);
    assert_eq!(live(&mut g).cam, (13, 13), "a click looks");
    assert!(live(&mut g).outbox.is_empty());

    feed(&mut s, &mut g, &[Event::RightClick { x, y }]);
    let moved = |b: &LiveBattle, verb| matches!(b.outbox.last(), Some(BattleOp::Command { verb: v, at: (20, 20), .. }) if *v == verb);
    assert!(moved(live(&mut g), Verb::Move), "a right click moves the held men there");

    feed(&mut s, &mut g, &[Event::KeyDown(Key::Char('A')), press((20, 20))]);
    assert!(moved(live(&mut g), Verb::AttackMove), "armed, the press is the attack-move");
    assert_eq!(live(&mut g).outbox.len(), 2);
    let cam = live(&mut g).cam;
    feed(&mut s, &mut g, &[to((60, 60)), Event::Release { x, y }]);
    assert_eq!(live(&mut g).cam, cam, "and that press does not hold the view");
    assert_eq!(live(&mut g).outbox.len(), 2);
}

/// `BattleMap_Click` 0x00432443: men held, not paused, the left press orders. That press holds nothing.
/// Ablation, run: `overview_looks` without `overview_orders` pans after the order.
#[test]
fn classic_keeps_the_originals_press_and_pans_only_when_asked() {
    let mut g = game(BattleControls::Classic);
    let mut s = BattlefieldScreen::new();
    feed(&mut s, &mut g, &[press((20, 20)), to((50, 40))]);
    assert_eq!(live(&mut g).cam, (13, 13), "unset, Classic: the press looks and nothing follows the pointer");
    assert!(!live(&mut g).pan);

    g.prefs.minimap_view = Some(true);
    feed(&mut s, &mut g, &[Event::Release { x: 0, y: 0 }, press((20, 20)), to((50, 40))]);
    assert_eq!(live(&mut g).cam, (43, 33), "switched on, the same press is held");

    feed(&mut s, &mut g, &[Event::Release { x: 0, y: 0 }]);
    hold_a_man(&mut s, &mut g);
    let cam = live(&mut g).cam;
    feed(&mut s, &mut g, &[press((20, 20)), to((50, 40))]);
    let b = live(&mut g);
    assert_eq!(b.outbox.len(), 1, "the original's order from the panel: {:?}", b.outbox);
    assert_eq!(b.cam, cam, "and no pan behind it");
}

/// Ablation, run: `edge_scroll(edge, …)` with the pointer's own edge scrolls the view out from under the pan.
#[test]
fn a_held_pan_is_not_edge_scrolled() {
    let mut g = game(BattleControls::Modern);
    let mut s = BattlefieldScreen::new();
    let assets = Assets::placeholder();
    feed(&mut s, &mut g, &[press((40, 40))]);
    g.scroll_dir = Some(l2_view::campaign::Dir::W);
    for _ in 0..40 {
        s.update(&mut Ctx { game: &mut g, assets: &assets });
    }
    assert_eq!(live(&mut g).cam, (33, 33));
    feed(&mut s, &mut g, &[Event::Release { x: 0, y: 0 }]);
    for _ in 0..40 {
        s.update(&mut Ctx { game: &mut g, assets: &assets });
    }
    assert!(live(&mut g).cam.0 < 33, "released, the edge scrolls again");
}

/// `docs/netcode.md`: the view is presentation. Ablation, run: `out.bool(b.pan)` in `encode_battle`.
#[test]
fn a_pan_changes_no_digest_and_queues_no_command() {
    let mut g = game(BattleControls::Modern);
    let mut s = BattlefieldScreen::new();
    live(&mut g).deferred = true;
    let before = crate::net::digest(&g);
    feed(&mut s, &mut g, &[press((20, 20)), to((60, 50))]);
    let b = live(&mut g);
    assert!(b.pan && b.cam == (53, 43));
    assert!(b.outbox.is_empty() && b.awaiting.is_empty());
    assert_eq!(crate::net::digest(&g), before);
}

/// Ablation, run: without `b.pan = false` in `Machine::handle_event` a box over the field (Escape's,
/// a network wait) takes the release and the pointer moves the view with no button down; without
/// `live.pan &=` in `update` a pan goes on under the outcome banner, and without `pan_to`'s `Mode::Field` the pointer moves it first.
#[test]
fn a_pan_ends_when_the_release_cannot_reach_the_field() {
    let mut g = game(BattleControls::Modern);
    let assets = Assets::placeholder();
    let mut m = crate::screen::Machine::new(crate::screen::ScreenId::Battlefield);
    let (x, y) = px((20, 20));
    m.handle(Event::Click { x, y }, &mut Ctx { game: &mut g, assets: &assets });
    assert!(live(&mut g).pan);
    m.handle(Event::KeyDown(Key::Escape), &mut Ctx { game: &mut g, assets: &assets });
    m.handle(Event::Release { x, y }, &mut Ctx { game: &mut g, assets: &assets });
    assert!(!live(&mut g).pan, "Escape's box took the release");
    let mut s = BattlefieldScreen::new();
    feed(&mut s, &mut g, &[press((20, 20))]);
    live(&mut g).mode = crate::battlefield::Mode::Outcome;
    assert!(!live(&mut g).pan_to(px((40, 40)).0, px((40, 40)).1), "nor does the pointer move it before `update`");
    s.update(&mut Ctx { game: &mut g, assets: &assets });
    assert!(!live(&mut g).pan, "the battle is over");
}

/// Ablation, run: without `b.pan = false` in `Machine::focus_lost` the view follows the bare pointer after alt-tab.
#[test]
fn a_pan_ends_when_the_window_loses_focus() {
    let mut g = game(BattleControls::Modern);
    let assets = Assets::placeholder();
    let mut m = crate::screen::Machine::new(crate::screen::ScreenId::Battlefield);
    let (x, y) = px((20, 20));
    m.handle(Event::Click { x, y }, &mut Ctx { game: &mut g, assets: &assets });
    assert!(live(&mut g).pan);
    m.focus_lost(&mut Ctx { game: &mut g, assets: &assets });
    assert!(!live(&mut g).pan);
}
