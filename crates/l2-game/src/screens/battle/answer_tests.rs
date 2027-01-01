//! C431: the count behind `Battle_PromptTimedOut` (`0x004BBEA7`), and one answer to one question.

use super::*;
use crate::command::{tests::seated_question, Answer, AnswerBattle, DismissReport, GameCommand, Order};
use crate::game::{Assets, Game};
use crate::input::Event;
use crate::screen::{Ctx, Screen};
use crate::turn::{self, TurnStep};

fn lockstep(attacker: u8, defender: u8, me: u8) -> Game {
    let mut g = seated_question(attacker, defender);
    (g.net.lockstep, g.multiplayer, g.player) = (true, true, me);
    g
}

/// The answers sent in `frames` frames.
fn wait(g: &mut Game, a: &Assets, frames: u32) -> usize {
    let before = g.net.outbox.len();
    (0..frames).for_each(|_| time_the_answer(&mut Ctx { game: g, assets: a }));
    g.net.outbox.len() - before
}

/// `_DAT_0057a0d0` is stamped at each question (`004a0000.c:2931`). Ablation: `a.0 == q` in `time_the_answer`.
#[test]
fn each_question_has_its_own_twenty_seconds() {
    let (mut g, a) = (lockstep(1, 2, 1), Assets::placeholder());
    assert_eq!(wait(&mut g, &a, ANSWER_FRAMES), 0);
    let next = turn::Question { defender: 7, ..turn::pending_question(&g).expect("the first") };
    turn::suspend_on(&mut g, next);
    assert_eq!(wait(&mut g, &a, ANSWER_FRAMES), 0, "the second question was given the first one's time");
    assert_eq!(wait(&mut g, &a, 5), 1);
}

/// Ablations: `|| sent` in `BattlePromptScreen::handle`; `awaits` in it.
#[test]
fn a_second_press_before_the_answers_tick_sends_nothing() {
    let (mut g, a) = (lockstep(1, 2, 1), Assets::placeholder());
    wait(&mut g, &a, 1);
    let mut s = BattlePromptScreen::new();
    let r = widget_rect(DECLINE);
    for (moving, sent) in [(true, 0), (false, 1), (false, 1)] {
        g.net.moving = moving;
        s.handle(Event::Click { x: r.x + 2, y: r.y + 2 }, &mut Ctx { game: &mut g, assets: &a });
        assert_eq!(g.net.outbox.len(), sent);
    }
    assert!(matches!(g.net.outbox[0], GameCommand::AnswerBattle(_)));
}

/// Ablation: the `BYSTANDER_FRAMES` arm, either half of `Game::unseated` or `seats.first()` in it.
#[test]
fn a_question_whose_chooser_left_is_declined_after_thirty_seconds() {
    let a = Assets::placeholder();
    let mut g = lockstep(3, 4, 1);
    assert_eq!(wait(&mut g, &a, BYSTANDER_FRAMES), 0);
    assert_eq!(wait(&mut g, &a, 5), 1);
    assert_eq!(wait(&mut lockstep(3, 4, 2), &a, BYSTANDER_FRAMES + 5), 0, "one seat answers");
    for (x, y) in [(2, 3), (3, 2)] {
        assert_eq!(wait(&mut lockstep(x, y, 1), &a, BYSTANDER_FRAMES + 5), 0, "realm 2's own to answer");
    }
}

/// Ablation: `stalled` in `time_the_answer`, or any part of `Link::awaits`.
#[test]
fn the_count_stands_still_while_the_game_waits_for_a_player() {
    let a = Assets::placeholder();
    let waits: [fn(&mut crate::net::Link); 4] =
        [|n| n.stalled = true, |n| n.moving = true, |n| n.waiting = vec!["Bob".into()], |n| n.quiet = vec!["Bob".into()]];
    for wait_for in waits {
        let mut g = lockstep(1, 2, 1);
        wait_for(&mut g.net);
        assert_eq!(wait(&mut g, &a, ANSWER_FRAMES * 2), 0);
    }
}

/// Ablation: either `let … else` in `command/turn.rs`.
#[test]
fn an_answer_with_nothing_asked_opens_no_turn() {
    let mut g = lockstep(1, 2, 1);
    g.turn = None;
    assert_eq!(AnswerBattle { answer: Answer::Decline }.run(&mut g), TurnStep::Stuck);
    assert_eq!(DismissReport {}.run(&mut g), TurnStep::Stuck);
    assert!(g.turn.is_none());
}
