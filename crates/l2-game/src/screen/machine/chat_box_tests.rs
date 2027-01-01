//! C472, B398: a box that opens by itself takes nothing from the line being typed.

use super::chat::{FADE, HOLD};
use super::chat_tests::{Desk, ENTER};
use crate::input::{Event, Key};
use crate::net::chat::{HEARD_LIFE, TYPING_LIFE};
use crate::screen::{Ctx, ScreenId, Transition};
use l2_view::Canvas;

const RAISED: [ScreenId; 5] = [
    ScreenId::BattlePrompt,
    ScreenId::BattleResult,
    ScreenId::NetWait,
    ScreenId::Tip,
    ScreenId::Movie(crate::movie::Film::Castle(0)),
];

fn raise(d: &mut Desk, over: ScreenId) {
    if over == ScreenId::NetWait {
        d.game.net.waiting = vec!["Matilda".into()];
        [1, 2].iter().for_each(|&r| d.game.kingdom.realms[r].in_play = true);
    }
    d.m.apply(Transition::Push(over));
}

fn fought_over(game: &mut crate::Game) {
    let none = [0; l2_kingdom::unit::TROOP_TYPES];
    let q = crate::turn::Question {
        attacker: 1,
        defender: 2,
        county: 1,
        is_siege: false,
        attacker_owner: 1,
        defender_owner: 2,
        attacker_men: 50,
        defender_men: 80,
        attacker_roster: none,
        defender_roster: none,
        choice_owner: 1,
        castle_level: None,
    };
    crate::turn::suspend_on(game, q);
}

fn frames(d: &mut Desk, n: u32) {
    (0..n).for_each(|_| d.m.chat_frame(&mut Ctx { game: &mut d.game, assets: &d.assets }));
}

fn picture(d: &mut Desk) -> Canvas {
    let mut c = Canvas::screen();
    d.m.draw(&Ctx { game: &mut d.game, assets: &d.assets }, &mut c);
    c
}

/// Ablations: any name in `opens_by_itself`; `opens_by_itself` in `chat_has_keys`; in `opens`.
#[test]
fn a_line_is_typed_and_opened_under_every_box_that_opens_by_itself() {
    for over in RAISED {
        let mut d = Desk::new(ScreenId::Campaign);
        d.send(ENTER);
        d.text("Wai");
        raise(&mut d, over);
        d.text("t");
        d.send(ENTER);
        assert_eq!(d.game.net.chat.say, ["Wait"], "{over:?}");
        assert_eq!(d.m.top_id(), Some(over), "no key answered it");
        d.send(ENTER);
        d.text("a");
        assert_eq!(d.typing().as_deref(), Some("a"), "{over:?}: opened under it");
    }
}

/// The pixels inside the battle prompt's rim, whose own edge lets the map through, where `a` and `b` differ.
fn in_the_box(a: &Canvas, b: &Canvas) -> usize {
    let w = crate::screens::battle::window();
    let r = crate::input::Rect::new(w.x + 16, w.y + 16, w.w - 32, w.h - 32);
    let inside = |i: &usize| r.contains((i % 640) as i32, (i / 640) as i32);
    (0..a.pixels.len()).filter(inside).filter(|&i| a.pixels[i] != b.pixels[i]).count()
}

/// Ablations: `self.draw_chat_in_front`; `pointed`; `typing.is_some() ||`; `HOLD +`; `saturating_sub`; `FADE => Some(over)` for every part;
/// `self.dirty |= was`; `self.pointer_in &&`; `self.chat_ink = false` in `Machine::draw`; `INK` in `shown_palette`.
#[test]
fn a_box_covers_the_lines_until_the_pointer_is_on_them_or_a_line_is_typed() {
    let Some(dir) = l2_testkit::install_dir() else { l2_testkit::skip!("no install") };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("mounts");
    let mut d = Desk::new(ScreenId::Campaign);
    d.assets = crate::game::Assets::load(&platform.vfs).expect("loads");
    fought_over(&mut d.game);
    d.m.apply(Transition::Push(ScreenId::BattlePrompt));
    let bare = picture(&mut d);
    (0..8).for_each(|_| d.heard());
    d.send(Event::Pointer { x: 600, y: 200 });
    frames(&mut d, 1);
    let behind = picture(&mut d);
    assert_eq!(in_the_box(&bare, &behind), 0, "under the box");
    assert_ne!(bare.pixels, behind.pixels, "and seen below it");

    d.send(Event::Pointer { x: 40, y: 430 });
    frames(&mut d, 1);
    let front = picture(&mut d);
    assert!(in_the_box(&bare, &front) > 400, "{}", in_the_box(&bare, &front));
    d.send(Event::PointerLeft);
    frames(&mut d, HOLD);
    assert_eq!(picture(&mut d).pixels, front.pixels, "a short delay");
    d.m.dirty = false;
    frames(&mut d, FADE / 2);
    assert!(d.m.dirty, "drawn again");
    let half = picture(&mut d);
    assert!(in_the_box(&half, &front) > 200 && in_the_box(&half, &bare) > 200, "a fade");
    frames(&mut d, FADE);
    assert_eq!(picture(&mut d).pixels, behind.pixels);

    d.send(ENTER);
    frames(&mut d, 1);
    assert!(in_the_box(&bare, &picture(&mut d)) > 400, "typing");
    d.send(ENTER);
    frames(&mut d, HOLD + FADE);
    assert_eq!(in_the_box(&bare, &picture(&mut d)), 0);

    let boxed = d.m.shown_palette(&d.assets);
    assert_eq!(boxed.rgb(crate::net::chat::INK), crate::net::chat::CREAM);
    d.game.net.chat.close();
    picture(&mut d);
    assert_eq!(d.m.shown_palette(&d.assets).rgb(crate::net::chat::INK), d.assets.palette.rgb(crate::net::chat::INK), "the art's own again");
}

/// Ablations: `chat_takes_press` in `handle_event`; `mem::take` in it as `false`; `under_a_box` in it.
#[test]
fn a_press_on_the_lines_does_not_reach_the_box_under_them() {
    let mut d = Desk::new(ScreenId::Campaign);
    raise(&mut d, ScreenId::Tip);
    (0..8).for_each(|_| d.heard());
    let on = (40, 430);
    let presses = [Event::Click { x: 40, y: 430 }, Event::DoubleClick { x: 40, y: 430 }, Event::RightClick { x: 40, y: 430 }];
    for press in presses {
        d.send(press);
        assert!(d.m.chat_pressed, "{press:?}");
        d.send(Event::Release { x: on.0, y: on.1 });
        assert!(!d.m.chat_pressed);
        assert_eq!(d.m.top_id(), Some(ScreenId::Tip), "{press:?}");
    }
    d.send(Event::Click { x: 600, y: 200 });
    assert!(!d.m.chat_pressed, "beside them");
    let mut d = Desk::new(ScreenId::Campaign);
    d.heard();
    d.send(Event::Click { x: 20, y: 440 });
    assert!(!d.m.chat_pressed, "the map keeps its clicks");
}

/// Ablation: `&& self.under_a_box(game)` in `chat_has_keys`.
#[test]
fn a_box_the_player_opened_keeps_the_keys() {
    let mut d = Desk::new(ScreenId::Campaign);
    d.send(ENTER);
    d.m.apply(Transition::Push(ScreenId::Divide(1)));
    d.m.apply(Transition::Push(ScreenId::BattlePrompt));
    assert!(!d.m.under_a_box(&d.game), "the player's own box is between");
    d.text("x");
    assert_eq!(d.typing().as_deref(), Some(""), "no letter goes where the line is covered");
}

/// Ablations: `self.draft = ` in `frame`; its `filter`; `draft.take()` in `toggle`; `self.draft` in `close`.
#[test]
fn a_line_left_half_typed_comes_back_with_the_next_enter() {
    let mut d = Desk::new(ScreenId::Campaign);
    d.send(ENTER);
    d.text("Wai");
    frames(&mut d, TYPING_LIFE);
    assert_eq!(d.typing(), None, "the map has its keys again");
    d.send(ENTER);
    d.text("t");
    assert_eq!(d.typing().as_deref(), Some("Wait"));
    frames(&mut d, TYPING_LIFE);
    d.heard();
    d.send(Event::KeyDown(Key::End));
    d.send(ENTER);
    assert_eq!(d.typing().as_deref(), Some(""), "End drops it");
    d.text(" ");
    frames(&mut d, TYPING_LIFE);
    assert_eq!(d.game.net.chat.draft, None, "blank");
}

/// Ablations: `self.typing.is_some()` in `shown`; `RING` in `hear`; the clearing of `left` in `close`.
#[test]
fn the_earlier_lines_come_back_while_a_line_is_typed() {
    let mut d = Desk::new(ScreenId::Campaign);
    (0..9).for_each(|_| d.heard());
    frames(&mut d, HEARD_LIFE);
    let shown = |d: &Desk| d.game.net.chat.shown().count();
    assert_eq!((shown(&d), d.game.net.chat.is_up()), (0, false));
    d.send(ENTER);
    assert_eq!(shown(&d), crate::net::chat::RING);
    d.send(ENTER);
    assert_eq!(shown(&d), 0, "and go with it");
    d.heard();
    d.send(Event::KeyDown(Key::End));
    assert_eq!(shown(&d), 0);
}
