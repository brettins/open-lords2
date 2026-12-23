#![allow(unused_imports)]
use super::*;
use super::dismissal_and_timing::*;
use super::prompts_and_alliances::*;
use super::outcomes_and_obituaries::*;
use super::posting_and_sync::*;
use super::battle_drain::*;
use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::message::{self, category, Prompt, Record};
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::Game;
use l2_kingdom::victory::Outcome;

#[test]
fn the_scroll_paints_and_painting_it_again_changes_nothing() {
    let (mut g, a, mut m) = painted!();
    let bare = painting(&mut g, &a, &mut m);

    post(&mut g, notice(146));
    open_the_scroll(&mut m, &mut g, &a);
    let once = painting(&mut g, &a, &mut m);
    assert!(once.diff_count(&bare) > 0, "the window is on top of the map");

    let mut twice = once.clone();
    {
        let ctx = Ctx { game: &mut g, assets: &a };
        m.draw(&ctx, &mut twice);
    }
    assert_eq!(once.diff_count(&twice), 0, "an opaque blit drawn twice is the same picture");
}

#[test]
fn two_variants_of_one_group_draw_two_different_bodies() {
    let first = {
        let (mut g, a, mut m) = painted!();
        post(&mut g, Record { to: 0, group: 194, variant: 0, ..Record::default() });
        open_the_scroll(&mut m, &mut g, &a);
        painting(&mut g, &a, &mut m)
    };
    let second = {
        let (mut g, a, mut m) = painted!();
        post(&mut g, Record { to: 0, group: 194, variant: 5, ..Record::default() });
        open_the_scroll(&mut m, &mut g, &a);
        painting(&mut g, &a, &mut m)
    };
    assert!(
        first.diff_count(&second) > 0,
        "one group, two variants, one picture -- the body was not drawn",
    );
}

#[test]
fn the_scrolls_clickable_pictures_are_drawn_where_the_hit_tests_look() {
    let (mut g, a, mut m) = painted!();
    post(&mut g, alliance_offer(3));
    open_the_scroll(&mut m, &mut g, &a);

    let once = painting(&mut g, &a, &mut m);
    let mut again = once.clone();
    let record = *g.messages.open().expect("a record");
    {
        let ctx = Ctx { game: &mut g, assets: &a };
        l2_game::screens::message::repaint_clickables(&ctx, &mut again, &record);
    }
    assert_eq!(
        once.diff_count(&again),
        0,
        "the corner button and the two mailed hands were already painted",
    );
}

#[test]
fn a_notices_corner_button_is_drawn_too() {
    let (mut g, a, mut m) = painted!();
    post(&mut g, notice(146));
    open_the_scroll(&mut m, &mut g, &a);

    let once = painting(&mut g, &a, &mut m);
    let mut again = once.clone();
    let record = *g.messages.open().expect("a record");
    {
        let ctx = Ctx { game: &mut g, assets: &a };
        l2_game::screens::message::repaint_clickables(&ctx, &mut again, &record);
    }
    assert_eq!(once.diff_count(&again), 0);
}

/// `Battle_Frame` (`0x004B99C0`, `004b0000.c:6718-6721`) runs `FUN_004050C0` on `g_screenId` 0
/// with the tip up: a letter keeps the byte [V]. C284. Ablation: drop the `animate` call in
/// `Machine::update_screens` and no frame under the tip asks for a repaint.
#[test]
fn the_map_keeps_animating_under_a_floating_tip() {
    let (mut g, a, mut m) = world();
    g.prefs.tool_tips = false;
    g.prefs.tip_screens = false;
    message::post_tip(&mut g, 0xE6, (200, 150));
    open_the_scroll(&mut m, &mut g, &a);
    m.take_dirty();
    let mut repainted = false;
    for _ in 0..16 {
        tick(&mut m, &mut g, &a);
        repainted |= m.take_dirty();
    }
    assert_eq!(m.top_id(), Some(ScreenId::Message), "the tip is still up");
    assert!(repainted, "sixteen frames under the tip and the map's flag never moved");
}

/// `Msg_DrawWindow` (`0x0047309E`) places the category-4 box from `DAT_0053F0A0`/`DAT_0053F09C`,
/// which only `Industry_ToggleFromMap` (`0x0043D309`) writes [V]. C284. Ablation: draw the tip
/// at the pointer and the box moves with it.
#[test]
fn a_floating_tip_does_not_follow_the_pointer() {
    let (mut g, a, mut m) = painted!();
    let bare = painting(&mut g, &a, &mut m);
    message::post_tip(&mut g, 0xE6, (200, 150));
    open_the_scroll(&mut m, &mut g, &a);
    let before = painting(&mut g, &a, &mut m);
    assert!(before.diff_count(&bare) > 0, "the tip is on top of the map");
    send(&mut m, &mut g, &a, Event::Pointer { x: 40, y: 400 });
    let after = painting(&mut g, &a, &mut m);
    assert_eq!(before.diff_count(&after), 0, "the tip stayed where the click was");
}

/// The probe is the window's own top edge — inside the border and outside every
/// glyph and every button — so it is about `FUN_004093E0` and nothing else.
///
/// Ablating the text or either button leaves it alone; ablating the frame lets
/// the campaign map show through and this goes red.
///
/// The coordinates are pinned from the decompilation, not read back from
/// `frame_of`: `Msg_DrawWindow`'s category-`0x0B` arm is
/// `FUN_004093E0(0x10, 0x80, 0x1C, 0x0F)`.
#[test]
fn the_window_frame_covers_the_map_under_it() {
    let (mut g, a, mut m) = painted!();
    let bare = painting(&mut g, &a, &mut m);
    post(&mut g, alliance_offer(3));
    open_the_scroll(&mut m, &mut g, &a);
    let with_window = painting(&mut g, &a, &mut m);

    let (x, y) = (0x10usize, 0x80usize);
    let differs = (0..16)
        .filter(|dx| bare.at(x + dx, y) != with_window.at(x + dx, y))
        .count();
    assert!(
        differs > 0,
        "sixteen pixels of the window's top edge and not one of them changed -- \
         the frame was not drawn, or it was drawn somewhere else",
    );
}


/// #122, CNEW-edge-tip `[D]`: the tip over a wide frame is drawn beside the click, in the 640 the message screen
/// centres. Ablation: drop `- canvas.origin` in `draw_tip` and the box lands `origin` columns right.
#[test]
fn a_floating_tip_on_a_wide_frame_is_drawn_beside_the_click() {
    let (mut g, mut a, mut m) = world();
    a.frame_w = 853;
    g.prefs.tool_tips = false;
    g.prefs.tip_screens = false;
    let paint = |g: &mut Game, a: &Assets, m: &mut Machine| {
        let mut canvas = l2_view::Canvas::new(853, 480);
        m.draw(&Ctx { game: g, assets: a }, &mut canvas);
        canvas
    };
    let bare = paint(&mut g, &a, &mut m);
    message::post_tip(&mut g, 0xE6, (600, 150));
    open_the_scroll(&mut m, &mut g, &a);
    let tipped = paint(&mut g, &a, &mut m);
    let columns: Vec<i32> =
        (0..853).filter(|&x| (182..230).any(|y| tipped.pixels[y * 853 + x as usize] != bare.pixels[y * 853 + x as usize])).collect();
    let (first, last) = (*columns.first().expect("the tip is drawn"), *columns.last().unwrap());
    assert!((first - 432).abs() <= 8 && (last - 608).abs() <= 8, "the tip spans {first}..{last}, the click is at 600");
}
