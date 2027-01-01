//! C388: a battle whose seat goes to the computer, and a network save made in mid-battle.

use crate::kit::{self, Seat};
use crate::seats::{assets, two_worlds};
use l2_game::net::{self, NetGame, Request, Resume};
use l2_game::{command as cmd, turn, Game};
use l2_kingdom::{tables::Tables, unit::{Unit, UnitKind}};
use l2_net::{PlayerSlot, Simulation, Tick};
use l2_sim::{Side, SIDE_A, SIDE_B};
use std::time::{Duration, Instant};

fn host() -> PlayerSlot {
    PlayerSlot::new(0)
}

pub fn army(g: &mut Game, realm: u8, at: (u8, u8), men: i32) -> usize {
    let mut u = Unit::new(UnitKind::Army, realm, at.0, at.1);
    (u.men, u.troops[0]) = (men, men);
    u.county = g.kingdom.campaign.map.county_at(at.0, at.1);
    u.home_county = u.county;
    (u.moving, u.player_driven) = (false, true);
    u.owner_is_human = g.kingdom.realms[realm as usize].is_human;
    g.kingdom.campaign.units.spawn(u).expect("a free slot")
}

/// `mover`'s army beside `stander`'s, and the order that walks it there.
pub fn facing(game: &mut Game, mover: u8, stander: u8) -> cmd::MoveUnit {
    game.kingdom.options.fight_humans_only_byte = 1;
    let k = &game.kingdom;
    let county = k.county_ids().find(|&c| k.counties[c].owner == mover).expect("a county");
    let (x, y) = (game.anchor_x[county], game.anchor_y[county]);
    let beside = [(x + 1, y), (x, y + 1), (x - 1, y), (x, y - 1)];
    let beside = beside.into_iter().find(|&(x, y)| k.campaign.map.county_at(x, y) != 0).expect("land beside the town");
    let unit = army(game, mover, (x, y), 300);
    army(game, stander, beside, 300);
    cmd::MoveUnit { unit, dest: beside, merge: 0 }
}

/// The world runs until the battle is asked.
pub fn asked(mut game: Game, mover: u8, stander: u8) -> NetGame {
    let march = facing(&mut game, mover, stander);
    let slot = game.seats.iter().find(|&&(_, r)| r == mover).expect("a player moves").0;
    let mut sim = NetGame::new(game);
    sim.game.apply(slot, &march.into());
    for t in 0..2_000 {
        if turn::pending_question(&sim.game).is_some() {
            return sim;
        }
        sim.step(Tick(t), &[]);
    }
    panic!("no battle was asked");
}

fn fighting(game: Game, mover: u8, stander: u8) -> NetGame {
    let mut sim = asked(game, mover, stander);
    let q = turn::pending_question(&sim.game).unwrap();
    let seat = sim.game.seats.iter().find(|&&(_, r)| q.choice_for(&sim.game, r) == 1).expect("a chooser").0;
    sim.game.apply(seat, &cmd::TakeTheField {}.into());
    assert!(sim.game.battle.is_some(), "the field was refused");
    sim
}

pub fn commanded(g: &Game, side: Side) -> bool {
    let r = &g.battle.as_deref().expect("a battle").runner;
    let units: Vec<bool> = r.units.live().filter(|&u| r.units.get(u).side == side).map(|u| r.units.get(u).human).collect();
    let men: Vec<bool> = r.fighters.iter().filter(|f| f.side == side).map(|f| r.sim.figures[f.sim].owner_is_human).collect();
    assert!(!units.is_empty() && units.iter().chain(&men).all(|&h| h == units[0]), "one side, two commanders");
    units[0]
}

/// Ablation: the `set_commander` calls in `settle_unseated`.
#[test]
fn the_computer_commands_a_departed_players_men_for_the_rest_of_the_battle() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    let mut sim = fighting(two_worlds(&mut assets).0, 2, 1);
    assert!(commanded(&sim.game, SIDE_B) && commanded(&sim.game, SIDE_A));
    let at = |g: &Game| -> Vec<_> { g.battle.as_deref().unwrap().runner.fighters.iter().filter(|f| f.side == SIDE_B).map(|f| (f.x, f.y)).collect() };
    sim.game.apply(host(), &cmd::BattleOrder { op: l2_game::battlefield::BattleOp::Pause }.into());
    let start = at(&sim.game);
    (0..1_500).for_each(|t| sim.step(Tick(t), &[]));
    assert_eq!(at(&sim.game), start, "nobody has ordered them yet");
    sim.game.apply(host(), &cmd::ToComputer { realm: 2 }.into());
    assert!(!commanded(&sim.game, SIDE_B), "the leaver's men still wait for the leaver");
    assert!(commanded(&sim.game, SIDE_A), "the host's men are the host's");
    (0..6_000).for_each(|t| sim.step(Tick(t), &[]));
    assert!(sim.game.battle.as_deref().is_none_or(|b| b.over()) || at(&sim.game) != start, "the computer gave no order");
}

/// Ablation: the battle arm of `settle_unseated`.
#[test]
fn a_battle_with_no_player_left_in_it_is_settled() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    let mut sim = fighting(two_worlds(&mut assets).0, 2, 3);
    sim.game.apply(host(), &cmd::ToComputer { realm: 2 }.into());
    assert!(sim.game.battle.is_none(), "a battle nobody is shown goes on");
    assert!(turn::pending_question(&sim.game).is_none());
    let was = sim.game.turns_played;
    for t in 0..20_000 {
        sim.game.issue(cmd::EndTurn {});
        for o in std::mem::take(&mut sim.game.net.outbox) {
            sim.game.apply(host(), &o);
        }
        sim.step(Tick(t), &[]);
        if sim.game.turns_played > was {
            return;
        }
    }
    panic!("the season never turned");
}

/// Ablation: the question arm of `settle_unseated`.
#[test]
fn a_battle_question_with_no_player_left_to_answer_it_is_answered() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    let mut sim = asked(two_worlds(&mut assets).0, 2, 3);
    sim.game.apply(host(), &cmd::ToComputer { realm: 2 }.into());
    assert!(turn::pending_question(&sim.game).is_none(), "nobody can answer it");
    assert!(sim.game.battle.is_none());
}

/// The host still answers. Ablation: `||` for `&&` in `settle_unseated`'s question arm.
#[test]
fn a_question_the_host_can_answer_waits_for_the_host() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    for (mover, stander) in [(1, 2), (2, 1)] {
        let mut sim = asked(two_worlds(&mut assets).0, mover, stander);
        sim.game.apply(host(), &cmd::ToComputer { realm: 2 }.into());
        let q = turn::pending_question(&sim.game).expect("still asked");
        assert_eq!(q.choice_for(&sim.game, 1), 1, "the host chooses");
    }
}

pub fn resumed(assets: &l2_game::game::Assets, bytes: Vec<u8>, newcomer: bool) -> Vec<Seat> {
    resumed_at(assets, bytes, newcomer).0
}

/// The seats, and the host's port.
pub fn resumed_at(assets: &l2_game::game::Assets, bytes: Vec<u8>, newcomer: bool) -> (Vec<Seat>, u16) {
    let saved = l2_game::save::decode(&bytes, Tables::DEFAULT).expect("the save reads");
    let (first, port) = kit::host_of(assets, Some(Resume::of(&saved, bytes)));
    let mut seats = vec![first, Seat::joiner("Matilda", if newcomer { 9 } else { 1 }, port)];
    let t0 = Instant::now();
    while seats[0].game.net.roster.len() < 2 {
        assert!(t0.elapsed() < Duration::from_secs(30), "the room never filled");
        seats.iter_mut().for_each(|s| s.pump(assets));
        std::thread::sleep(Duration::from_millis(1));
    }
    if newcomer {
        seats[0].game.net.requests.push(Request::Assign { slot: PlayerSlot::new(1), realm: 3 });
    }
    kit::start(&mut seats, assets, 2);
    (seats, port)
}

pub fn in_step(seats: &[Seat]) {
    let t = kit::common_tick(seats);
    assert!(seats[0].hash_at(t).is_some());
    assert_eq!(seats[0].hash_at(t), seats[1].hash_at(t), "the seats disagree at {t:?}");
    assert_eq!(seats.iter().map(|s| s.live().session.divergences()).sum::<u32>(), 0);
}

/// Realm 1 fights realm 2; saved by the host in mid-battle.
pub fn saved_in_battle(assets: &l2_game::game::Assets) -> Vec<u8> {
    let (mut first, _) = kit::game(assets, 2);
    net::own_seat(&mut first[0].game);
    let game = std::mem::replace(&mut first[0].game, Game::new(1));
    let mut sim = fighting(game, 1, 2);
    (0..200).for_each(|t| sim.step(Tick(t), &[]));
    l2_game::save::encode(&sim.game)
}

#[test]
fn a_save_made_in_mid_battle_continues_with_both_players_in_step() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("midbattle");
        let mut seats = resumed(&assets, saved_in_battle(&assets), false);
        for s in &seats {
            assert!(commanded(&s.game, SIDE_A) && commanded(&s.game, SIDE_B));
            assert!(s.game.battle.as_deref().unwrap().paused, "Battle_EnterScreen 0x00477C89 loads it paused");
        }
        kit::until(&mut seats, &assets, "both run", |s| s.iter().all(|x| x.tick() > 60));
        let men = |s: &Seat, side| s.game.battle.as_deref().map(|b| (b.owner, b.runner.men_of_side(side)));
        assert_eq!((men(&seats[0], SIDE_B).unwrap().0, men(&seats[1], SIDE_B).unwrap().0), (1, 2), "each draws its own side");
        seats[1].game.issue(cmd::BattleOrder { op: l2_game::battlefield::BattleOp::Pause });
        kit::until(&mut seats, &assets, "the battle runs", |s| s.iter().all(|x| x.game.battle.as_deref().is_some_and(|b| !b.paused)));
        seats[0].game.issue(cmd::BattleOrder { op: l2_game::battlefield::BattleOp::Autocalc });
        kit::until(&mut seats, &assets, "the retreat is taken", |s| s.iter().all(|x| x.game.battle.as_deref().is_some_and(|b| b.autocalc)));
        seats[0].game.issue(cmd::FinishBattle {});
        kit::until(&mut seats, &assets, "the battle ends", |s| s.iter().all(|x| x.game.battle.is_none()));
        let was = seats[0].game.turns_played;
        kit::until(&mut seats, &assets, "a season passes", |s| s.iter().all(|x| x.game.turns_played > was));
        in_step(&seats);
    });
}

/// Ablation: the `settle_unseated` call in `resume::build`.
#[test]
fn the_computer_fights_for_a_player_who_did_not_come_back() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("midbattle2");
        let mut seats = resumed(&assets, saved_in_battle(&assets), true);
        for s in &seats {
            assert!(!commanded(&s.game, SIDE_A), "nobody commands the missing player's men");
            assert!(commanded(&s.game, SIDE_B));
        }
        seats[0].game.issue(cmd::BattleOrder { op: l2_game::battlefield::BattleOp::Pause });
        kit::until(&mut seats, &assets, "they fight on", |s| s.iter().all(|x| x.tick() > 600));
        in_step(&seats);
    });
}

/// Ablation: the `hand_over` call in `hand_to_ai`; `b.deferred = false` in `continue_alone` (the battle never moves again).
#[test]
fn a_joiner_whose_game_stops_in_mid_battle_fights_the_computer() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("midbattle3");
        let mut seats = resumed(&assets, saved_in_battle(&assets), false);
        kit::until(&mut seats, &assets, "both run", |s| s.iter().all(|x| x.tick() > 20));
        seats[0].game.leaving = Some(l2_game::screens::leave::Leaving::ToRoom);
        kit::until(&mut seats, &assets, "the end is told", |s| s[1].game.net.halted.is_some());
        seats.remove(0);
        let g = &seats[0].game;
        assert!(!commanded(g, SIDE_B), "the lost host's men wait for the host");
        assert!(commanded(g, SIDE_A), "the joiner's men are the joiner's");
        let g = &mut seats[0].game;
        net::continue_alone(g);
        let tick = g.battle.as_deref().unwrap().runner.tick;
        let mut m = l2_game::screen::Machine::new(l2_game::screen::ScreenId::Battlefield);
        let mut ctx = l2_game::screen::Ctx { game: g, assets: &assets };
        ctx.issue(cmd::BattleOrder { op: l2_game::battlefield::BattleOp::Pause });
        (0..60).for_each(|_| m.update(&mut ctx));
        assert!(g.battle.as_deref().unwrap().runner.tick > tick, "the battle stands still");
    });
}

/// C403. Ablation: `hosting = true` in `take_over` (nobody orders the lost host's men).
#[test]
fn a_joiner_who_loses_the_host_in_mid_battle_hosts_it_and_fights_on() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("midbattle4");
        let mut seats = resumed(&assets, saved_in_battle(&assets), false);
        kit::until(&mut seats, &assets, "both run", |s| s.iter().all(|x| x.tick() > 20));
        drop(seats.remove(0));
        kit::until(&mut seats, &assets, "a new host", |s| s[0].game.net.hosting);
        let at = seats[0].tick();
        seats[0].game.net.computer_plays = true;
        kit::until(&mut seats, &assets, "the battle goes on", |s| s[0].tick() > at + 100);
        let g = &seats[0].game;
        assert!(g.net.halted.is_none() && !commanded(g, SIDE_B) && commanded(g, SIDE_A));
    });
}

/// A halted game keeps its seats. Ablation: `person` in `chooser`.
#[test]
fn a_question_between_a_player_and_a_realm_handed_over_is_the_players() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    let mut sim = asked(two_worlds(&mut assets).0, 2, 1);
    let q = turn::pending_question(&sim.game).unwrap();
    assert_eq!(q.choice_for(&sim.game, 1), 2, "the attacker's to answer");
    sim.game.kingdom.realms[2].is_human = false;
    assert_eq!(q.choice_for(&sim.game, 1), 1);
}

/// `FUN_0043BDCD` (`0x0043BDCD`) writes a network Autocalc's casualties back. Ablation: `write_casualties` in `settle_unseated`.
#[test]
fn a_battle_settled_for_a_departed_player_keeps_its_dead() {
    let Some(mut assets) = assets() else { l2_testkit::skip!("no install") };
    for cut in [SIDE_A, SIDE_B] {
        let mut sim = fighting(two_worlds(&mut assets).0, 2, 3);
        let b = sim.game.battle.as_deref_mut().unwrap();
        let (cut_unit, other) = if cut == SIDE_B { (b.attacker, b.defender) } else { (b.defender, b.attacker) };
        for f in b.runner.fighters.iter().filter(|f| f.side == cut) {
            b.runner.sim.figures[f.sim].men = 1;
        }
        sim.game.apply(host(), &cmd::ToComputer { realm: 2 }.into());
        let units = &sim.game.kingdom.campaign.units;
        assert!(units.get(other).is_some(), "the few beat the many");
        assert!(units.get(cut_unit).is_none_or(|u| u.men < 100), "the dead came back");
    }
}

/// Ablation: `hand_over` in `saves::alone`.
#[test]
fn a_network_save_in_mid_battle_loaded_by_one_player_gives_the_other_side_to_the_computer() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("midbattle4");
        let bytes = saved_in_battle(&assets);
        let path = std::env::temp_dir().join(format!("l2-alone-{}.l2sav", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        let game = l2_game::saves::read_path(&path, Tables::DEFAULT).expect("the save loads");
        let _ = std::fs::remove_file(&path);
        assert!(!commanded(&game, SIDE_A) && commanded(&game, SIDE_B));
    });
}
