//! #493: a season that ends under a battle screen still gets its fade and its autosave
//! (`Turn_Tick` `0x0049A010` phase 7, `Season_FinishFade` `0x0049A3E6`).

use super::*;
use l2_game::command::{AnswerBattle, DismissReport, EndTurn, GameCommand};
use l2_game::game::Assets;
use l2_game::input::{Event, Rect};
use l2_game::net::NetGame;
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::screens::{battle, map};
use l2_net::{Canonical, Command, PlayerSlot, Simulation, Tick};

const FRAMES: u32 = 40_000;
/// The host's realm in the network test; no side of the battles.
const HOST: u8 = 3;

/// [`world`] at the player's phase 4, the AI lords done.
fn ready() -> Game {
    let (mut g, _) = world(true);
    g.kingdom.turn.players_turn_open = true;
    g.kingdom.turn.phase = l2_kingdom::phase::Phase::PlayersTurn;
    for realm in g.kingdom.realms.iter_mut() {
        realm.ai_step = l2_kingdom::AI_STEP_DONE;
    }
    g.kingdom.realms[HUMAN as usize].ai_step = 1;
    g
}

fn click(m: &mut Machine, ctx: &mut Ctx, r: Rect) {
    let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
    m.handle(Event::Click { x, y }, ctx);
    m.handle(Event::Release { x, y }, ctx);
}

/// What one season played on the screens showed.
#[derive(Debug, Default, PartialEq, Eq)]
struct Seen {
    prompts: u32,
    fields: u32,
    reports: u32,
    autosaves: u32,
}

/// End Turn on the map, every prompt answered with `thumb`, a battle taken settled by its Autocalc, and
/// the frames after the season until the next player's turn.
fn play(thumb: (i32, i32, usize, i32), speed: Option<i32>) -> Seen {
    let mut g = ready();
    g.prefs.game_speed = speed.unwrap_or(g.prefs.game_speed);
    let assets = Assets::placeholder();
    let ctx = &mut Ctx { game: &mut g, assets: &assets };
    let mut m = Machine::new(ScreenId::Campaign);
    m.pace_by_speed = speed.is_some();
    let start = ctx.game.turns_played;
    let mut seen = Seen::default();
    let mut last = None;
    m.handle(map::END_TURN_BUTTON.click(), ctx);
    for _ in 0..FRAMES {
        m.update(ctx);
        assert!(ctx.game.net.done.is_none(), "the fade starts on the next frame");
        seen.autosaves += u32::from(m.take_autosave());
        let top = m.top_id();
        let new = top != last;
        last = top.clone();
        match top {
            Some(ScreenId::BattlePrompt) => {
                seen.prompts += u32::from(new);
                click(&mut m, ctx, battle::widget_rect(thumb));
            }
            Some(ScreenId::BattleResult) => {
                seen.reports += 1;
                click(&mut m, ctx, battle::ok_rect());
                // Before the fade's first frame, as during it: no second turn.
                if m.top_id() == Some(ScreenId::Campaign) {
                    m.handle(map::END_TURN_BUTTON.click(), ctx);
                }
            }
            Some(ScreenId::Battlefield) => {
                seen.fields += u32::from(new);
                if let Some(b) = ctx.game.battle.as_mut() {
                    b.confirm_autocalc();
                }
            }
            Some(ScreenId::Message) => drop(l2_game::message::dismiss(ctx.game)),
            _ => {}
        }
        let played = ctx.game.turns_played > start && ctx.game.net.done.is_none();
        if played && m.fade().is_none() && ctx.game.kingdom.turn.phase == l2_kingdom::phase::Phase::PlayersTurn {
            assert_eq!(ctx.game.turns_played, start + 1, "one End Turn, one season");
            assert!(!turn::turn_in_flight(ctx.game), "no second turn was started");
            return seen;
        }
    }
    panic!("the season never came round: {seen:?}");
}

/// The last report's OK ends the season. Ablations: `hand_to_map` in `DismissReport`, or the `done` arm of
/// `MapScreen::wind` (no fade, no autosave); `fade_due` in `end_turn` (a second turn starts).
#[test]
fn a_season_ended_by_dismissing_a_report_fades_and_autosaves() {
    let seen = play(battle::DECLINE, None);
    assert_eq!(seen, Seen { prompts: 2, fields: 0, reports: 2, autosaves: 1 });
}

/// Speed 10 is a tick every 92 ms (`FUN_004BB978`, `004b0000.c:7638`), so the OK falls between two ticks and a
/// letter could come first. Ablation: `fade_due` in `Machine::wind_turn`.
#[test]
fn the_fade_waits_for_no_tick_at_a_slow_game_speed() {
    let seen = play(battle::DECLINE, Some(10));
    assert_eq!(seen, Seen { prompts: 2, fields: 0, reports: 2, autosaves: 1 });
}

/// The same end reached through `FinishBattle`. Ablation: `hand_to_map` in `DismissReport`.
#[test]
fn a_season_ended_after_a_battle_taken_to_the_field_fades_and_autosaves() {
    let seen = play(battle::TAKE_THE_FIELD, None);
    assert_eq!(seen, Seen { prompts: 2, fields: 2, reports: 2, autosaves: 1 });
}

/// C257: the host's season save, when the order that ends the season is `DismissReport`. It opens the turn
/// that just began, and is the host's though the other seat ended it. Ablations: `keep_season_save` in
/// `step_game`; the same call moved into `hand_to_map` (the save names the other seat's realm).
#[test]
fn the_host_keeps_a_season_save_when_a_report_ends_the_season() {
    let mut g = ready();
    let (host, other) = (PlayerSlot::new(0), PlayerSlot::new(1));
    (g.seats, g.player) = (vec![(host, HOST), (other, HUMAN)], HOST);
    let realm = &mut g.kingdom.realms[HOST as usize];
    (realm.in_play, realm.is_human, realm.strength) = (true, true, 3);
    (g.net.lockstep, g.net.hosting, g.multiplayer) = (true, true, true);
    let start = g.turns_played;
    let mut sim = NetGame::new(g);
    let mut dismissed = 0;
    for t in 0..FRAMES {
        let g = &sim.game;
        let order: Option<GameCommand> = if turn::pending_question(g).is_some() {
            Some(AnswerBattle { answer: Answer::Decline }.into())
        } else if turn::pending_report(g).is_some() {
            dismissed += 1;
            Some(DismissReport {}.into())
        } else if turn::turn_in_flight(g) || t > 0 {
            None
        } else {
            Some(EndTurn {}.into())
        };
        let orders: Vec<_> = order
            .iter()
            .map(|o| Command { slot: other, seq: 0, payload: Canonical::bytes_of(o) })
            .collect();
        sim.step(Tick(t), &orders);
        if sim.game.turns_played > start {
            break;
        }
    }
    assert_eq!((sim.game.turns_played, dismissed), (start + 1, 2), "the second report's order ended it");
    assert!(sim.game.net.done.is_some(), "the seat's map has the season to show");
    let bytes = sim.game.season_save.take().expect("the host keeps the season");
    let saved = l2_game::save::decode(&bytes, l2_kingdom::tables::Tables::DEFAULT).expect("it loads");
    assert_eq!((saved.turns_played, saved.player), (start + 1, HOST));
}
