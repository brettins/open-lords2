//! C447: a save after every battle a person is in. Ours: the original writes only at a new game and a
//! season's end (`Save_RotateAndWrite` `0x0049A453`).

use super::*;
use l2_game::{save, saves};
use l2_kingdom::phase::Phase;
use l2_kingdom::tables::Tables;

/// [`world`] with both garrisons the computer's and both besiegers ready, at turn phase 2's start.
fn sieges_due() -> (Game, Vec<(usize, usize)>) {
    let (mut g, pairs) = world(true);
    for &(_, besieger) in &pairs {
        g.kingdom.campaign.units.get_mut(besieger).unwrap().siege_seasons_left = 1;
    }
    g.kingdom.turn.phase = Phase::ArmyMovement;
    g.kingdom.turn.step = 0;
    (g, pairs)
}

/// The next siege asked, as `(attacker, defender)`; `None` once the player's turn has come.
fn next_siege(g: &mut Game) -> Option<(usize, usize)> {
    for _ in 0..turn::MAX_TICKS {
        if let Some(q) = turn::pending_question(g) {
            return Some((q.attacker, q.defender));
        }
        if g.kingdom.turn.phase == Phase::PlayersTurn {
            return None;
        }
        turn::open_turn(g);
    }
    panic!("the opening never ended");
}

fn load(bytes: &[u8]) -> Game {
    let mut g = save::decode(bytes, Tables::DEFAULT).expect("the save loads");
    save::resume(&mut g);
    g
}

/// Two sieges in one phase 2: the save between them holds the first's end and still asks the second.
/// Ablation: `keep_save` in `advance` (no save).
#[test]
fn the_save_between_two_sieges_still_asks_the_second() {
    let (mut g, pairs) = sieges_due();
    let first = next_siege(&mut g).expect("the first siege");
    assert!(g.after_battle.save.is_none(), "nothing before a battle");
    let _ = turn::answer_battle(&mut g, Answer::Decline);
    let mut back = load(&g.after_battle.save.take().expect("a save as the battle ends"));
    assert_eq!(back.kingdom.campaign.units, g.kingdom.campaign.units, "the first battle's losses");

    let _ = turn::dismiss_report(&mut g);
    let second = next_siege(&mut g).expect("the second siege");
    assert_ne!(first, second);
    assert_eq!(next_siege(&mut back), Some(second), "after a load");
    assert_eq!(pairs.len(), 2);

    for w in [&mut g, &mut back] {
        let _ = turn::answer_battle(w, Answer::Decline);
        assert!(w.after_battle.save.is_some(), "one save for each battle");
        let _ = turn::dismiss_report(w);
        assert_eq!(next_siege(w), None);
    }
    assert_eq!(back.kingdom.campaign.units, g.kingdom.campaign.units, "the loaded game plays on the same");
}

/// The sweep has ticked an army before the battle and does not tick it again after a load.
/// Ablations: `sweep::encode` writing `None`; `Stage::Phase` in `resume_sweep`.
#[test]
fn a_siege_still_building_loses_one_season_not_two() {
    let (mut g, pairs) = sieges_due();
    let waiting = pairs[0].1;
    let u = g.kingdom.campaign.units.get_mut(waiting).unwrap();
    u.engines[0].ordered = 4;
    l2_kingdom::siege::recompute_build_time(&mut g.kingdom.campaign.units, waiting);
    let left = |g: &Game| g.kingdom.campaign.units.get(waiting).unwrap().siege_seasons_left;
    let before = left(&g);
    assert_eq!(next_siege(&mut g).map(|q| q.0), Some(pairs[1].1));
    let _ = turn::answer_battle(&mut g, Answer::Decline);
    let mut back = load(&g.after_battle.save.take().expect("a save"));
    let _ = turn::dismiss_report(&mut g);
    for w in [&mut g, &mut back] {
        assert_eq!(next_siege(w), None);
        assert_eq!(left(w), before - 1);
    }
}

/// A siege fought on the field, and a save made by hand under its question, which holds no sweep.
/// Ablations: `keep_save` in `advance`; `between` in `sweep::encode`.
#[test]
fn a_siege_fought_on_the_field_is_saved_as_it_ends() {
    let (mut g, _) = sieges_due();
    next_siege(&mut g).expect("the first siege");
    assert!(!turn::turn_in_flight(&load(&save::encode(&g))), "the question is not in the save");
    assert!(turn::take_the_field(&mut g));
    let _ = turn::finish_battle(&mut g);
    let back = load(&g.after_battle.save.take().expect("a save"));
    assert!(back.battle.is_none());
    assert_eq!(back.kingdom.campaign.units, g.kingdom.campaign.units);
}

/// C468: the exit box offers no save over a question, and does once the battle is on the field.
/// Ablations: `p.question.is_none()` in `save_holds`; `game.battle.is_some()` in `save_keeps_all`.
#[test]
fn a_battle_question_is_the_one_thing_a_save_would_lose() {
    let (mut g, _) = sieges_due();
    assert!(turn::save_keeps_all(&g));
    next_siege(&mut g).expect("the first siege");
    assert!(!turn::save_keeps_all(&g));
    assert!(turn::take_the_field(&mut g));
    assert!(turn::save_keeps_all(&g));
}

/// A battle with another queued behind it is saved once the queue is empty: a save holds no queue.
/// Ablation: `sorties.is_empty()` in `save_holds`.
#[test]
fn a_battle_with_another_waiting_is_saved_after_the_last() {
    let (mut g, pairs) = world(true);
    let sorties: Vec<_> = pairs
        .iter()
        .zip([1u8, 3])
        .map(|(&(mover, occupant), county)| l2_kingdom::units_tick::Encounter { mover, occupant, county })
        .collect();
    turn::raise_sorties(&mut g, &sorties);
    let _ = turn::answer_battle(&mut g, Answer::Decline);
    assert!(g.after_battle.save.is_none(), "the second would be lost");
    let _ = turn::dismiss_report(&mut g);
    let _ = turn::answer_battle(&mut g, Answer::Decline);
    assert!(g.after_battle.save.is_some());
}

/// Ablation: `after_battle.due = false` in `finish_tick` (a second save of the same world, a frame after the season's).
#[test]
fn the_seasons_own_autosave_covers_a_battle_that_ended_it() {
    let (mut g, _) = world(true);
    assert_eq!(season(&mut g).len(), 2);
    let _ = turn::open_turn(&mut g);
    assert!(g.after_battle.save.is_none());
}

/// Ablations: `AUTOSAVES[0]` for `BATTLE_SAVE` in `write_battle`; the `lockstep` test there.
#[test]
fn one_battle_save_is_written_over_apart_from_the_turns() {
    let dir = std::env::temp_dir().join(format!("l2-c447-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _scope = saves::scoped_dir(&dir);
    let mut g = Game::new(1);
    saves::rotate_and_write(&g).expect("the turn's");
    assert!(saves::write_battle(&mut g).is_none(), "no battle, no file");
    for turns in 1..=4 {
        g.turns_played = turns;
        g.after_battle.save = Some(save::encode(&g));
        saves::write_battle(&mut g).expect("one waits").expect("it is written");
    }
    let turns = |n: &str| saves::read(n, Tables::DEFAULT).expect("readable").turns_played;
    assert_eq!((turns("lastbattle"), turns("lastturn"), saves::list().len()), (4, 0, 2));
    g.net.lockstep = true;
    g.turns_played = 5;
    g.after_battle.save = Some(save::encode(&g));
    saves::write_battle(&mut g).expect("one waits").expect("it is written");
    assert_eq!((turns(saves::NET_BATTLE_SAVE), turns("lastbattle")), (5, 4));
    assert_eq!(saves::list().len(), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A network game: the host's alone, with the host as `player` though the other seat's order ended the battle.
/// Ablations: the `hosting` test in `keep_save`; the `local_realm` swap there.
#[test]
fn only_the_host_keeps_a_battle_save_and_as_itself() {
    use l2_net::{Canonical, Command, PlayerSlot, Simulation, Tick};
    const HOST: u8 = 3;
    for hosting in [true, false] {
        let (mut g, _) = sieges_due();
        let (host, other) = (PlayerSlot::new(0), PlayerSlot::new(1));
        g.seats = vec![(host, HOST), (other, HUMAN)];
        let realm = &mut g.kingdom.realms[HOST as usize];
        (realm.in_play, realm.is_human, realm.strength) = (true, true, 3);
        let (me, slot) = if hosting { (HOST, host) } else { (HUMAN, other) };
        (g.player, g.net.me) = (me, Some(slot));
        (g.net.lockstep, g.net.hosting, g.multiplayer) = (true, hosting, true);
        let mut sim = l2_game::net::NetGame::new(g);
        let mut t = 0;
        while turn::pending_question(&sim.game).is_none() {
            assert!(t < turn::MAX_TICKS, "no siege asked");
            sim.step(Tick(t), &[]);
            t += 1;
        }
        let asked = turn::pending_question(&sim.game);
        let order: l2_game::command::GameCommand = l2_game::command::AnswerBattle { answer: Answer::Decline }.into();
        sim.step(Tick(t), &[Command { slot: other, seq: 0, payload: Canonical::bytes_of(&order) }]);
        // C431: no report holds a network game, so the same tick asks the next siege.
        assert_ne!(turn::pending_question(&sim.game), asked, "the first battle was settled");
        let saved = sim.game.after_battle.save.take().map(|b| load(&b).player);
        assert_eq!(saved, hosting.then_some(HOST));
    }
}
