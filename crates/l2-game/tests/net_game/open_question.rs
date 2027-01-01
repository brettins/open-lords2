//! C431: the battle question's limit with another box over it, and a report when one seat is left.

use crate::open_boxes::table;
use l2_game::command::{self as cmd, Answer};
use l2_game::input::{Event, Key};
use l2_game::screen::{Ctx, ScreenId};
use l2_game::screens::battle::ANSWER_FRAMES;
use l2_game::turn;

/// The original's clock runs on under a box (`0x004BBEA7`) [V]. Ablation: `time_the_answer` in `MapScreen::wind`.
#[test]
fn the_leave_box_over_a_question_does_not_stop_its_clock() {
    let Some(mut t) = table(2) else { l2_testkit::skip!("no install") };
    t.attack();
    let from = t.seats[0].tick();
    let s = &mut t.seats[0];
    s.screens.handle(Event::KeyDown(Key::Escape), &mut Ctx { game: &mut s.game, assets: &t.assets });
    assert_eq!(s.screens.top_id(), Some(ScreenId::Leave));
    t.until("an answer", |s| s.iter().all(|s| turn::pending_question(&s.game).is_none()));
    assert!((ANSWER_FRAMES - 5..ANSWER_FRAMES + 60).contains(&(t.seats[0].tick() - from)));
    t.agree();
}

/// A joiner's realm goes to the computer (C260) and the host fights on. Ablation: `seated()` for
/// `multiplayer` in `turn::engine::control::advance` (the report never opens and the world stops).
#[test]
fn the_last_seat_left_reads_its_report_and_plays_on() {
    let Some(mut t) = table(3) else { l2_testkit::skip!("no install") };
    t.until("the first ticks", |s| s.iter().all(|s| s.tick() > 5));
    t.seats[0].game.issue(cmd::ToComputer { realm: 2 });
    t.until("one seat", |s| s.iter().all(|s| s.game.seats.len() == 1));
    t.attack();
    t.seats[0].game.issue(cmd::AnswerBattle { answer: Answer::Decline });
    t.until("the report", |s| s[0].screens.top_id() == Some(ScreenId::BattleResult));
    assert!(turn::report_shown(&t.seats[0].game).is_some());
    t.seats[0].close(&t.assets);
    t.frames(20);
    assert_eq!(t.seats[0].screens.top_id(), Some(ScreenId::Campaign));
    assert!(!turn::turn_in_flight(&t.seats[0].game));
}
