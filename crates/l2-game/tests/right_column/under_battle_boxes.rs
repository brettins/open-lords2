//! #494: `Screen_FrameInput`'s (`0x0042FF10`) epilogue in a battle, `BattleMap_Click` (`0x00432443`), under a box.

use l2_game::battlefield::{BattleOp, LiveBattle, OVERVIEW, TILE, VIEW};
use l2_game::game::{Assets, BattleControls};
use l2_game::input::Event;
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::screens::{confirm::Ask, options::Page};
use l2_game::Game;
use l2_sim::{runner::Army, Troop};

const ME: u8 = 1;

const PASS: [ScreenId; 7] = [
    ScreenId::Confirm(Ask::Quit),
    ScreenId::Confirm(Ask::Retreat),
    ScreenId::About,
    ScreenId::Options(Page::Help),
    ScreenId::Options(Page::Advanced),
    ScreenId::Options(Page::Sound),
    ScreenId::Options(Page::Display),
];

fn battle(controls: BattleControls, fw: i32) -> (Game, Assets) {
    let field = l2_sim::terrain::build(&vec![0u8; l2_sim::terrain::CELLS], 1);
    let runner = l2_sim::runner::BattleRunner::deploy_armies(
        field,
        0x5EED,
        Army { troops: &[(Troop::Swordsmen, 12u16)], owner: ME, human: true },
        Army { troops: &[(Troop::Peasants, 8u16)], owner: 2, human: true },
    );
    let mut b = LiveBattle::new(runner, 0, 0, 0, None, ME, ME);
    b.paused = false;
    b.deferred = true;
    let mut g = Game::new(1);
    g.battle = Some(Box::new(b));
    g.prefs.battle_controls = controls;
    let mut a = Assets::placeholder();
    a.frame_w = fw;
    (g, a)
}

fn live(g: &mut Game) -> &mut LiveBattle {
    g.battle.as_deref_mut().expect("a battle")
}

fn pick_the_men(g: &mut Game) {
    let b = live(g);
    for f in 0..b.runner.fighters.len() {
        b.runner.select_figure(f, ME);
    }
    assert!(b.picked_count() > 0);
}

/// The overview pixel of a cell, in the columns of a frame `fw` wide: the panel keeps the right edge (C300).
fn px(cell: (i32, i32), fw: i32) -> (i32, i32) {
    (OVERVIEW.x + cell.0 * 2 + fw - 640, OVERVIEW.y + cell.1 * 2)
}

/// The press under `over`: the screen on top after it, the camera's move, and what the battle was sent.
fn press(g: &mut Game, a: &Assets, over: ScreenId, right: bool) -> (Option<ScreenId>, bool, Vec<BattleOp>) {
    let mut m = Machine::new(ScreenId::Battlefield);
    m.push(over);
    let (x, y) = px((60, 60), a.frame_w);
    let before = live(g).cam;
    let event = if right { Event::RightPress { x, y } } else { Event::Click { x, y } };
    m.handle(event, &mut Ctx { game: g, assets: a });
    let b = live(g);
    (m.top_id(), b.cam != before, std::mem::take(&mut b.outbox))
}

/// `BattleMap_Click`'s else-arm, and `if (g_battlePhase == 0) g_screenId = 0` (`00420000.c:7708`) leaving the box.
/// Ablation: `passes_the_overview_press` answering false; at 960, `event` without its `map_x`.
#[test]
fn a_press_on_the_overview_moves_the_view_and_the_box_stays() {
    for fw in [640, 960] {
        for controls in [BattleControls::Classic, BattleControls::Modern] {
            for over in PASS.into_iter().chain([ScreenId::Tip]) {
                let (mut g, a) = battle(controls, fw);
                let got = press(&mut g, &a, over, false);
                assert_eq!(got, (Some(over), true, vec![]), "{over:?} {controls:?} at {fw}");
                assert!(!live(&mut g).pan, "the release goes to the box, so nothing may be held");
            }
        }
    }
}

/// C465. Ablation: the `boxes_hold` return in `minimap_press`.
#[test]
fn a_held_box_keeps_the_overviews_press() {
    for over in PASS.into_iter().chain([ScreenId::Tip]) {
        for right in [false, true] {
            let (mut g, a) = battle(BattleControls::Classic, 960);
            g.prefs.boxes_hold = true;
            pick_the_men(&mut g);
            assert_eq!(press(&mut g, &a, over, right), (Some(over), false, vec![]), "{over:?}, right {right}");
        }
    }
}

/// `BattleMap_Click`'s guard (`0x00432443`): the left press orders the picked men unless paused, and the right looks.
/// Ablation: `press_under_a_box` passing `epilogue` a constant `right`; its `RightPress` arm gone.
#[test]
fn a_left_press_sends_the_picked_men_and_a_right_press_looks() {
    for over in PASS {
        let (mut g, a) = battle(BattleControls::Classic, 640);
        pick_the_men(&mut g);
        let (top, moved, sent) = press(&mut g, &a, over, false);
        assert_eq!((top, moved), (Some(over), false), "{over:?}: an order leaves the view");
        assert!(matches!(sent[..], [BattleOp::Order { cell: (60, 60), .. }]), "{over:?}: {sent:?}");

        let looked = (Some(over), true, vec![]);
        assert_eq!(press(&mut g, &a, over, true), looked, "{over:?}: the right press");
        let (mut g, a) = battle(BattleControls::Classic, 640);
        pick_the_men(&mut g);
        live(&mut g).paused = true;
        assert_eq!(press(&mut g, &a, over, false), looked, "{over:?}: paused");
    }
}

/// `Battle_UpdateHover` (`0x0047ED9B`) runs every frame of a battle (`004b0000.c:6751`), so an enemy pointed at before
/// the box opened is not the overview order's target. Ablation: `update_hover` in `press_under_a_box`.
#[test]
fn an_order_under_a_box_forgets_the_enemy_the_pointer_left() {
    let (mut g, a) = battle(BattleControls::Classic, 640);
    pick_the_men(&mut g);
    let b = live(&mut g);
    let foe = (0..b.runner.fighters.len()).find(|&f| b.runner.selected_by(f) != ME).expect("an enemy");
    let (cx, cy) = (b.runner.fighters[foe].x as i32, b.runner.fighters[foe].y as i32);
    b.cam = (cx - 7, cy - 7);
    b.pointer = (VIEW.x + 7 * TILE + 16, VIEW.y + 7 * TILE + 16);
    b.pointer_in = true;
    b.update_hover();
    assert_eq!(b.hover.enemy, Some(foe), "the pointer is on him");
    let (_, _, sent) = press(&mut g, &a, ScreenId::Confirm(Ask::Quit), false);
    assert_eq!(sent, vec![BattleOp::Order { cell: (60, 60), target: None, woodland: false }]);
}

/// `[D]` Modern's right button orders (C272), so under a box its press is left alone.
/// Ablation: `!right &&` in `press_under_a_box`.
#[test]
fn a_modern_right_press_under_a_box_does_nothing() {
    let (mut g, a) = battle(BattleControls::Modern, 640);
    let over = ScreenId::Confirm(Ask::Quit);
    assert_eq!(press(&mut g, &a, over, true), (Some(over), false, vec![]));
}

/// The menu bar's `0x32` ends `goto LAB_00431f25` (`00420000.c:7537-7542`), past the epilogue `[V]`; the rest are ours `[D]`.
/// Ablation: `passes_the_overview_press` answering true.
#[test]
fn a_screen_that_does_not_pass_the_press_keeps_it() {
    let keeps = [ScreenId::MenuBar(0), ScreenId::Help, ScreenId::BattleKeys, ScreenId::Options(Page::Battlefield)];
    for over in keeps {
        let (mut g, a) = battle(BattleControls::Classic, 640);
        let (_, moved, sent) = press(&mut g, &a, over, false);
        assert!(!moved && sent.is_empty(), "{over:?}: {sent:?}");
    }
}
