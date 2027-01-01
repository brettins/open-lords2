//! C472, B398: a box that opens by itself takes nothing from the line being typed.

use super::chat_tests::{Desk, ENTER};
use crate::input::{Event, Key};
use crate::net::chat::{HEARD_LIFE, OVER_BOX, TYPING_LIFE};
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
    (0..n).for_each(|_| d.m.chat_frame(&mut d.game));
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

/// Ablation: `under` in `Machine::draw` as `false`.
#[test]
fn the_box_is_drawn_before_the_lines() {
    let Some(dir) = l2_testkit::install_dir() else { l2_testkit::skip!("no install") };
    let platform = l2_mods::Platform::builder().base(&dir).build().expect("mounts");
    let mut d = Desk::new(ScreenId::Campaign);
    d.assets = crate::game::Assets::load(&platform.vfs).expect("loads");
    fought_over(&mut d.game);
    d.m.apply(Transition::Push(ScreenId::BattlePrompt));
    let mut bare = picture(&mut d);
    (0..2).for_each(|_| d.heard());
    d.send(ENTER);
    let with = picture(&mut d);
    d.m.draw_chat(&Ctx { game: &mut d.game, assets: &d.assets }, &mut bare);
    let border = crate::screens::battle::window();
    let covered = (0..(border.y + border.h) as usize * 640).filter(|&i| bare.pixels[i] != with.pixels[i]).count();
    assert_eq!(covered, 0);
}

/// Ablations: `opens_by_itself` as `true`; `&& self.under_a_box(game)` in `chat_has_keys`; `over_box` in `draw_chat` as `false`.
#[test]
fn the_lines_stand_over_a_box_that_opened_by_itself_and_clear_of_its_words() {
    for over in [ScreenId::BattlePrompt, ScreenId::NetWait, ScreenId::Tip] {
        let mut d = Desk::new(ScreenId::Campaign);
        if over == ScreenId::BattlePrompt {
            fought_over(&mut d.game);
        }
        raise(&mut d, over);
        let bare = picture(&mut d);
        (0..8).for_each(|_| d.heard());
        d.send(ENTER);
        d.text("Hold on");
        let with = picture(&mut d);
        let changed: Vec<usize> = (0..bare.pixels.len()).filter(|&i| bare.pixels[i] != with.pixels[i]).map(|i| i / 640).collect();
        assert!(changed[0] as i32 >= OVER_BOX - 1, "{over:?}: row {}", changed[0]);
        let border = crate::screens::battle::window();
        let on_it = changed.iter().filter(|&&y| (y as i32) < border.y + border.h).count();
        assert!(on_it > 200, "{over:?}: {on_it} pixels of the messages");
    }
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
