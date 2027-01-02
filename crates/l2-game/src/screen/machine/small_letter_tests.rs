//! C469: a letter and a resize under small menus and a small side panel.

use super::boxes_tests::{open, press, world};
use crate::message::{category, Record};
use crate::screen::{nav::UNDER, Ctx, ScreenId};
use crate::screens::options::{Page, Setting};

/// C465: a click anywhere on the map closes a plain letter, also where the original has its panel.
/// Ablation, run: `y < UNDER` out of `letter_holds`.
#[test]
fn a_click_on_the_map_beside_a_small_panel_closes_a_letter() {
    let Some((mut game, mut assets)) = world() else { l2_testkit::skip!("no game install or no battle-before.sav") };
    (assets.frame_w, assets.window_scale) = (960, 4);
    (game.prefs.small_menus, game.prefs.small_panel, game.prefs.boxes_hold) = (Some(true), true, true);
    let (me, county) = (game.player, game.selected);
    for x in [60, 840] {
        let mut g = game.clone();
        let mut m = open(None, &mut g, &assets);
        g.messages.enqueue(Record { to: me, from: 2, group: 170, variant: 0, category: category::LETTER, county, spare: 0, payload: 0 }, me);
        (0..4).for_each(|_| { m.update(&mut Ctx { game: &mut g, assets: &assets }); });
        assert!(m.ids().contains(&ScreenId::Message));
        let nav = m.nav(&g, &assets).expect("something is small");
        assert_eq!(nav.for_map(x, 400).1 >= UNDER, x == 840, "one place is under the original's panel");
        press(&mut m, (x, 400), &mut g, &assets);
        assert!(!m.ids().contains(&ScreenId::Message), "at {x}");
    }
}

/// A press that comes after a resize and before the next draw finds the box at its new place.
/// Ablation, run: the sizes out of `place_boxes`'s test.
#[test]
fn a_press_right_after_a_resize_lands_on_the_box() {
    let Some((mut game, mut assets)) = world() else { l2_testkit::skip!("no game install or no battle-before.sav") };
    game.prefs.small_menus = Some(true);
    (assets.frame_w, assets.window_scale) = (853, 3);
    let id = ScreenId::Options(Page::Display);
    let mut m = open(Some(id), &mut game, &assets);
    (assets.frame_w, assets.window_scale) = (960, 4);
    let at = open(Some(id), &mut game.clone(), &assets).boxes.only().expect("one box").1;
    let (close, r) = (Page::Display.close_at(), m.nav(&game, &assets).expect("small").ratio);
    press(&mut m, (r.to_frame(close.0 + 12 + at.dx), r.to_frame(close.1 + 12 + at.dy)), &mut game, &assets);
    assert_eq!(m.ids(), [ScreenId::Campaign]);
}

/// C259's sharp text stays on a Normal side panel under small menus.
/// Ablation, run: `on_the_panel` always drawing on a canvas of its own.
#[test]
fn a_normal_panel_keeps_its_sharp_text_under_small_menus() {
    let Some((mut game, mut assets)) = world() else { l2_testkit::skip!("no game install or no battle-before.sav") };
    (assets.frame_w, assets.window_scale) = (853, 3);
    (game.prefs.small_menus, game.prefs.small_panel) = (Some(true), false);
    let mut m = open(None, &mut game, &assets);
    let mut canvas = l2_view::Canvas::new(853, 480);
    canvas.enable_sharp();
    m.draw(&Ctx { game: &mut game, assets: &assets }, &mut canvas);
    let on = &canvas.sharp.as_ref().expect("sharp").on;
    assert!((60..480).any(|y| on[y * 853 + 853 - 162..(y + 1) * 853].contains(&true)));
}

/// Under small menus the options box stays put while *Side panel* changes, so the same spot changes it back,
/// and takes the middle of the map again when it next opens.
/// Ablations, run: `stay` false in `Boxes::restart`; the boxes before kept when the new list is empty.
#[test]
fn the_open_box_stays_put_when_the_side_panel_changes() {
    let Some((mut game, mut assets)) = world() else { l2_testkit::skip!("no game install or no battle-before.sav") };
    game.prefs.small_menus = Some(true);
    (assets.frame_w, assets.window_scale) = (960, 4);
    let id = ScreenId::Options(Page::Enhanced);
    let mut m = open(Some(id), &mut game, &assets);
    let first = m.boxes.only().expect("one box").1;
    let r = m.nav(&game, &assets).expect("small").ratio;
    let row = Page::Enhanced.rows().iter().find(|r| r.setting == Setting::SmallPanel).expect("the row");
    let arrow = row.widget_at;
    let spot = (r.to_frame(arrow.0 + 12 + first.dx), r.to_frame(arrow.1 + 12 + first.dy));
    for small in [true, false, true] {
        press(&mut m, spot, &mut game, &assets);
        assert_eq!(game.prefs.small_panel, small);
        m.draw(&Ctx { game: &mut game, assets: &assets }, &mut l2_view::Canvas::new(960, 480));
        assert_eq!(m.boxes.only().expect("one box").1, first);
    }
    let close = Page::Enhanced.close_at();
    press(&mut m, (r.to_frame(close.0 + 12 + first.dx), r.to_frame(close.1 + 12 + first.dy)), &mut game, &assets);
    assert_eq!(m.ids(), [ScreenId::Campaign]);
    for id in [None, Some(id)] {
        id.into_iter().for_each(|id| m.push(id));
        m.draw(&Ctx { game: &mut game, assets: &assets }, &mut l2_view::Canvas::new(960, 480));
    }
    assert_ne!(m.boxes.only().expect("one box").1, first, "the middle of the wider map");
}
