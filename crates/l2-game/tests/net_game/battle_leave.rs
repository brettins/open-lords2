//! C388: a player who leaves in a battle is waited for, and the computer fights on only when it is told to.

use crate::battle_handover::{army, commanded, in_step, resumed_at, saved_in_battle};
use crate::kit::{self, Seat};
use crate::leave_tcp::leave;
use crate::rejoin_tcp::knock;
use crate::seats::assets;
use l2_game::command as cmd;
use l2_game::game::Assets;
use l2_game::input::Event;
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_game::screens::{leave::LeaveScreen, net_wait::NetWaitScreen};
use l2_game::turn;
use l2_sim::{SIDE_A, SIDE_B};

/// The host is held on Matilda, and her men are still hers.
fn waits(seats: &mut [Seat], assets: &Assets) {
    kit::until(seats, assets, "the host waits", |s| s[0].game.net.waiting == ["Matilda"]);
    kit::run(seats, assets, 400);
    let frozen = seats[0].tick();
    kit::run(seats, assets, 300);
    assert_eq!(seats[0].tick(), frozen, "the game goes on");
    assert!(seats[0].game.kingdom.realms[2].is_human, "the computer took the realm unasked");
}

/// C388: the host, after Matilda leaves a running battle.
fn left(assets: &Assets) -> (Vec<Seat>, u16) {
    let (mut seats, port) = resumed_at(assets, saved_in_battle(assets), false);
    seats[1].game.issue(cmd::BattleOrder { op: l2_game::battlefield::BattleOp::Pause });
    kit::until(&mut seats, assets, "the battle runs", |s| s.iter().all(|x| x.game.battle.as_deref().is_some_and(|b| !b.paused)));
    let mut matilda = seats.pop().unwrap();
    // Ablations: the `battle_waits_for` arm of `LeaveScreen::lines`; `in_play` in `turn::battle_waits_for`.
    for (in_play, says) in [(false, "The computer will play your realm."), (true, "The battle will wait for you.")] {
        matilda.game.kingdom.realms[2].in_play = in_play;
        assert_eq!(LeaveScreen::lines(&Ctx { game: &mut matilda.game, assets })[1], says);
    }
    let own = l2_kingdom::Quirks::FAITHFUL;
    assert_ne!(matilda.game.kingdom.options.quirks, own);
    matilda.game.net.own_fixes = Some(own);
    // Ticks for her last frame to run.
    for _ in 0..40 {
        seats[0].pump(assets);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    leave(&mut matilda, assets);
    assert_eq!(matilda.game.kingdom.options.quirks, own);
    waits(&mut seats, assets);
    // Ablation: `leaving.is_none()` in `leave::to_front_end`.
    assert_eq!(seats[0].live().session.divergences(), 0, "her last ticks ran on her own fixes");
    (seats, port)
}

/// Ablation: the `battle_waits_for` arm of `Live::leaving` (the computer fights on at once).
#[test]
fn a_battle_stands_still_when_a_player_leaves_until_the_host_lets_the_computer_play() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("battleleave");
        let (mut seats, _) = left(&assets);
        assert!(commanded(&seats[0].game, SIDE_A));
        let frozen = seats[0].tick();
        let mut m = Machine::new(ScreenId::Campaign);
        {
            let mut ctx = Ctx { game: &mut seats[0].game, assets: &assets };
            (0..3).for_each(|_| m.update(&mut ctx));
            assert_eq!(m.ids(), [ScreenId::Campaign, ScreenId::Battlefield, ScreenId::NetWait]);
            assert_eq!(NetWaitScreen::names(&ctx), ["Matilda"]);
            kit::shot(&mut m, &ctx, "battle-leave");
            let b = NetWaitScreen::buttons(&ctx)[0];
            m.handle(Event::Click { x: b.x + 4, y: b.y + 4 }, &mut ctx);
        }
        kit::until(&mut seats, &assets, "the battle goes on", |s| s[0].tick() > frozen + 60);
        assert!(!commanded(&seats[0].game, SIDE_A) && commanded(&seats[0].game, SIDE_B));
        assert!(!seats[0].game.kingdom.realms[2].is_human);
    });
}

/// Ablation: the `battle_waits_for` arm of `Live::leaving` (her seat is retired).
#[test]
fn a_player_who_left_a_battle_can_come_back_to_it() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("battleback");
        let (mut seats, port) = left(&assets);
        let at = seats[0].tick();
        knock(&mut seats, &assets, Seat::joiner("Matilda", 1, port)).expect("taken back");
        kit::until(&mut seats, &assets, "both run on", |s| s.iter().all(|x| x.tick() > at + 100));
        assert!(seats.iter().all(|s| commanded(&s.game, SIDE_A) && commanded(&s.game, SIDE_B)));
        in_step(&seats);
    });
}

/// Ablation: the `battle_waits_for` arm of `Live::remove_seat`.
#[test]
fn a_player_removed_in_a_battle_is_waited_for() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("battleremoved");
        let (mut seats, _) = resumed_at(&assets, saved_in_battle(&assets), false);
        seats[1].live.as_mut().unwrap().session.set_input_delay(5_000);
        kit::until(&mut seats, &assets, "she is removed", |s| s[0].game.net.waiting == ["Matilda"]);
        // C403: her game would ask for its seat back.
        seats.pop();
        waits(&mut seats, &assets);
    });
}

/// Ablations: `pending_question` out of `turn::mid_battle`; `self.dropped(&[peer])` in `Live::hold`.
#[test]
fn a_battle_not_yet_begun_waits_for_the_player_who_left() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("battleasked");
        let (mut first, _) = kit::game(&assets, 2);
        l2_game::net::own_seat(&mut first[0].game);
        let g = &mut first[0].game;
        g.kingdom.options.fight_humans_only_byte = 1;
        let k = &g.kingdom;
        let county = k.county_ids().find(|&c| k.counties[c].owner == 2).expect("a county");
        let (x, y) = (g.anchor_x[county], g.anchor_y[county]);
        let beside = [(x + 1, y), (x, y + 1), (x - 1, y), (x, y - 1)];
        let dest = beside.into_iter().find(|&(x, y)| k.campaign.map.county_at(x, y) != 0).expect("land");
        let unit = army(g, 2, (x, y), 300);
        army(g, 1, dest, 300);
        let (mut seats, _) = resumed_at(&assets, l2_game::save::encode(g), false);
        seats[1].game.issue(cmd::MoveUnit { unit, dest, merge: 0 });
        for _ in 0..20_000 {
            if seats.iter().all(|s| turn::pending_question(&s.game).is_some()) {
                break;
            }
            seats.iter_mut().for_each(|s| s.pump(&assets));
        }
        assert!(turn::pending_question(&seats[0].game).is_some(), "no battle was asked");
        let mut matilda = seats.pop().unwrap();
        leave(&mut matilda, &assets);
        for _ in 0..200 {
            seats[0].pump(&assets);
            if !seats[0].game.net.waiting.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(seats[0].game.net.notice.as_ref().map(|n| n.0.as_str()), Some("Matilda left."));
        // Not `waits`: `Seat::play` would answer the question.
        for _ in 0..600 {
            seats[0].pump(&assets);
        }
        assert_eq!(seats[0].game.net.waiting, ["Matilda"]);
        assert!(seats[0].game.kingdom.realms[2].is_human && turn::pending_question(&seats[0].game).is_some());
    });
}
