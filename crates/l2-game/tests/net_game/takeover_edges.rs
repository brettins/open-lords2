//! C403: what a broken line, an old key, an eager click or a false host could do to a game changing hosts.

use crate::battle_handover::{commanded, resumed, saved_in_battle};
use crate::fight::{asked, facing};
use crate::kit;
use crate::seats::{assets, two_worlds};
use crate::takeover::{hosts, play_on_together, service, with_seats};
use l2_kingdom::victory::Outcome;
use l2_game::command::{Answer, AnswerBattle, MoveUnit};
use l2_game::game::Assets;
use l2_game::net::{own_seat, resync, Live, QUIET, TIMEOUT};
use l2_game::text::PlayerName;
use l2_game::{turn, Game};
use l2_game::screens::leave::Leaving;
use l2_sim::{SIDE_A, SIDE_B};
use l2_net::{PlayerSlot, Rejoin, Roster, TcpTransport, Tick};

/// The host has not missed the seat, whose own end alone broke: it is found again however long the
/// host takes. Ablation: `budget = 2 * TIMEOUT` in `Search::listen`.
#[test]
fn a_line_that_broke_at_one_end_is_mended() {
    with_seats("takeover-half", 3, |mut seats, assets| {
        let kit::Seat { live, game, .. } = &mut seats[2];
        live.as_mut().unwrap().cut_alone(game);
        kit::until(&mut seats, assets, "looking", |s| s[2].game.net.host_silent);
        for i in 0..TIMEOUT + 4 * QUIET {
            seats.iter_mut().for_each(|s| s.pump(assets));
            // The host's frames are slower.
            if i % 2 == 0 {
                seats[2].pump(assets);
            }
            std::thread::sleep(std::time::Duration::from_micros(200));
        }
        play_on_together(&mut seats, assets);
        assert_eq!(seats[0].game.seats.len(), 3);
    });
}

/// The first player back with a new host sees who else is awaited, and could give them away.
/// Ablations: `may_give` in `stop_waiting`; `settling` in `move_to` (the box offers it).
#[test]
fn a_player_back_first_cannot_give_away_the_others() {
    with_seats("takeover-eager", 4, |mut seats, assets| {
        seats.remove(0);
        let late = seats.iter().position(|s| s.game.net.me == Some(PlayerSlot::new(3))).unwrap();
        let late = seats.remove(late);
        let realm = late.game.player as usize;
        let back = |s: &kit::Seat| s.game.net.waiting.len() == 2;
        kit::until(&mut seats, assets, "one is back", |s| s.iter().any(hosts) && s.iter().all(back));
        let first = seats.iter().position(|s| !hosts(s)).unwrap();
        assert!(seats[first].game.net.host_silent, "the box offers it");
        seats[first].game.net.computer_plays = true;
        kit::run(&mut seats, assets, 60);
        let kept = |s: &kit::Seat| s.game.kingdom.realms[realm].is_human && !s.game.net.waiting.is_empty();
        assert!(seats.iter().all(kept), "one click gave a friend away");
    });
}

/// Red on ablation of `spend_key` in `name_heir`.
#[test]
fn a_player_no_longer_next_in_line_holds_a_dead_key() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("takeover-key");
        let (mut seats, _) = kit::game_by_code(&assets, 3, &service());
        let key = |s: &[kit::Seat]| s[0].live().pass().map(|p| p.key);
        kit::until(&mut seats, &assets, "a key", |s| key(s).is_some());
        let old = key(&seats);
        let next = seats.iter().position(|s| s.game.net.me == Some(PlayerSlot::new(1))).unwrap();
        seats[next].game.leaving = Some(Leaving::Leave);
        kit::until(&mut seats, &assets, "a new key", |s| key(s).is_some_and(|k| Some(k) != old));
    });
}

/// The room plays its next game by code too, with a key the last game's next in line does not hold.
/// Ablations: `by_code` in `to_the_room`; `spend_key` in `into_room`.
#[test]
fn a_second_game_from_the_room_still_goes_by_code() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("takeover-second");
        let (mut seats, _) = kit::game_by_code(&assets, 3, &service());
        let key = |s: &[kit::Seat]| s[0].live().pass().map(|p| p.key);
        kit::until(&mut seats, &assets, "a key", |s| key(s).is_some());
        let old = key(&seats);
        seats[0].game.campaign.outcome = Outcome::Won;
        seats[0].game.leaving = Some(Leaving::Over);
        kit::until(&mut seats, &assets, "stopped", |s| s.iter().skip(1).all(|s| s.game.net.room));
        for s in seats.iter_mut().skip(1) {
            s.game.leaving = Some(Leaving::ToRoom);
        }
        kit::until(&mut seats, &assets, "in the room", |s| s.iter().all(|s| s.live.is_none() && s.names().len() == 3));
        kit::start(&mut seats, &assets, 3);
        kit::until(&mut seats, &assets, "a key", |s| key(s).is_some());
        kit::run(&mut seats, &assets, 60);
        assert_ne!(key(&seats), old);
        assert!(seats.iter().skip(1).all(|s| s.game.net.by_code));
        seats.remove(0);
        kit::until(&mut seats, &assets, "the lost host awaited alone", |s| {
            s.iter().all(|s| s.game.net.waiting.len() == 1 && !s.game.net.host_silent)
        });
        seats[1].game.net.computer_plays = true;
        play_on_together(&mut seats, &assets);
    });
}

/// A world whose seats cannot be is refused before any of it is taken in. Ablation: the check in `adopt`
/// (`name_of` indexes past the lords' names); #728: `player_names` there.
#[test]
fn a_world_with_impossible_seats_is_refused() {
    let seat = PlayerSlot::new;
    for (seats, ok) in [
        (vec![(seat(0), 1), (seat(1), 2)], true),
        (vec![(seat(0), 200), (seat(1), 2)], false),
        (vec![(seat(0), 1), (seat(0), 2)], false),
        (vec![(seat(0), 2), (seat(1), 2)], false),
    ] {
        let mut world = Game::new(1);
        world.seats = seats.clone();
        world.player_names[3] = PlayerName::new("Matilda");
        let mut mine = Game::new(1);
        let took = resync::adopt(&mut mine, &mut 0, &resync::encode(&world, 0));
        assert_eq!(took.is_ok(), ok, "{seats:?}: {took:?}");
        assert_eq!(mine.seats == seats, ok);
        assert_eq!(mine.player_names[3] == world.player_names[3], ok, "a realm keeps a name its lord took away");
    }
}

/// A host who says goodbye in a battle is waited for, and one answer gives the realm away.
/// Ablations: `battle_waits_for` in `seats::goodbye` (the computer has it at once), and `waits ||` beside it.
#[test]
fn a_host_who_leaves_in_mid_battle_is_waited_for() {
    host_leaves(true);
}

/// Ablation: `pending_question` in `mid_battle`.
#[test]
fn a_host_who_leaves_while_the_battle_is_asked_is_waited_for() {
    host_leaves(false);
}

fn host_leaves(fought: bool) {
    kit::big_stack(move || {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope(if fought { "takeover-midbattle" } else { "takeover-asked" });
        let (save, march) = if fought { (saved_in_battle(&assets), None) } else {
            let (save, march) = saved_before_battle(&assets);
            (save, Some(march))
        };
        let mut seats = resumed(&assets, save, false);
        kit::until(&mut seats, &assets, "both run", |s| s.iter().all(|x| x.tick() > 20));
        if let Some(m) = march {
            let _ = seats[0].game.issue(m);
        }
        kit::until(&mut seats, &assets, "a battle", |s| {
            s.iter().all(|s| s.game.battle.is_some() == fought && (fought || turn::pending_question(&s.game).is_some()))
        });
        let realm = seats[0].game.player as usize;
        seats[0].game.leaving = Some(Leaving::Leave);
        seats[0].pump(&assets);
        seats.remove(0);
        kit::until(&mut seats, &assets, "a new host", hosts_all);
        let at = seats[0].tick();
        assert_eq!(seats[0].game.net.notice.as_ref().map(|n| n.0.as_str()), Some("Richard left."));
        kit::run(&mut seats, &assets, 200);
        assert_eq!((seats[0].game.net.waiting.len(), seats[0].tick()), (1, at), "the game waits");
        assert!(seats[0].game.kingdom.realms[realm].is_human);
        seats[0].game.net.computer_plays = true;
        kit::until(&mut seats, &assets, "the game goes on", |s| s[0].tick() > at + 100);
        let g = &seats[0].game;
        assert!(!g.kingdom.realms[realm].is_human);
        assert!(!fought || (!commanded(g, SIDE_B) && commanded(g, SIDE_A)));
    });
}

/// Realm 1's army beside realm 2's, and the order for the battle to be asked: a save keeps no question.
fn saved_before_battle(assets: &Assets) -> (Vec<u8>, MoveUnit) {
    let (mut first, _) = kit::game(assets, 2);
    own_seat(&mut first[0].game);
    let march = facing(&mut first[0].game, 1, 2);
    (l2_game::save::encode(&first[0].game), march)
}

/// A defeated host has no realm to wait for, so the others' battle goes on. Ablation: `in_play` in `turn::battle_waits_for`.
#[test]
fn a_fallen_host_who_leaves_does_not_stop_a_battle() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("takeover-fallen");
        let mut seats = resumed(&assets, saved_in_battle(&assets), false);
        kit::until(&mut seats, &assets, "both run", |s| s.iter().all(|x| x.tick() > 20));
        let realm = seats[0].game.player as usize;
        seats[0].game.leaving = Some(Leaving::Leave);
        seats[0].pump(&assets);
        seats.remove(0);
        seats[0].game.kingdom.realms[realm].in_play = false;
        kit::until(&mut seats, &assets, "a new host", hosts_all);
        assert!(seats[0].game.net.waiting.is_empty(), "nobody is waited for");
        let at = seats[0].tick();
        kit::until(&mut seats, &assets, "the battle goes on", |s| s[0].tick() > at + 100);
    });
}

/// A seat set back a few ticks by the new host meets its last battle again. Ablation: `contains` in `advance`.
#[test]
fn a_battle_met_twice_is_reported_once() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    let game = asked(two_worlds(&mut assets).0, 2, 1).game;
    let chooser = game.seats.iter().find(|s| turn::pending_question(&game).unwrap().choice_for(&game, s.1) == 1).unwrap().0;
    let decided = |mut g: Game| {
        g.apply(chooser, &AnswerBattle { answer: Answer::Decline }.into());
        g.net.reports
    };
    let once = decided(game.clone());
    assert_eq!(once.len(), 1);
    let mut again = game;
    again.net.reports = once.clone();
    assert_eq!(decided(again), once);
}

fn hosts_all(s: &[kit::Seat]) -> bool {
    s.iter().all(hosts)
}

fn rejoin() -> Rejoin {
    let slots = vec![PlayerSlot::new(0), PlayerSlot::new(1)];
    Rejoin {
        slot: slots[1],
        authority: slots[0],
        slots,
        retired: Vec::new(),
        seed: 1,
        next: Tick(9),
        hash: 0,
        roster: Roster::default(),
        state: Vec::new(),
        delay: 3,
    }
}

/// A false host's `Rejoin` is refused in words. Ablation: `r.check()?` in `Live::rejoin` (nothing refuses
/// these, and a panic follows for a world that loads).
#[test]
fn a_rejoin_that_makes_no_sense_is_refused() {
    let (us, them, far) = (PlayerSlot::new(1), PlayerSlot::new(0), PlayerSlot::new(4));
    let bad: [fn(&mut Rejoin, PlayerSlot, PlayerSlot); 5] = [
        |r, _, far| r.authority = far,
        |r, _, far| r.slot = far,
        |r, us, _| r.authority = us,
        |r, us, _| r.slots.push(us),
        |r, _, _| r.next = Tick(u32::MAX),
    ];
    assert_eq!((rejoin().slot, rejoin().authority), (us, them));
    assert_eq!(rejoin().check(), Ok(()));
    for spoil in bad {
        let mut r = rejoin();
        spoil(&mut r, us, far);
        let why = Live::rejoin(TcpTransport::empty(), &mut Game::new(1), &r).err().expect("refused");
        assert!(why == l2_net::DAMAGED, "{why}");
    }
}
