//! C257: in a network game the host's save is the game's, and a seat leaves from
//! the menu. Two seats over TCP on 127.0.0.1, pumped as the app pumps them:
//! `Live::pump`, then `net::end_session` between ticks.

use crate::live_tcp::connect;
use crate::seats::{assets, two_worlds};
use l2_game::command::{self as cmd, Answer};
use l2_game::net::{self, Driver, InstallId, Live};
use l2_game::screens::leave::{save_name, Leaving};
use l2_game::{saves, turn, Game};
use l2_kingdom::tables::Tables;
use l2_net::PlayerSlot;

const HOST: InstallId = InstallId([0xA1; 16]);
const JOINER: InstallId = InstallId([0xB2; 16]);
const MAX_PASSES: u32 = 30_000;

struct Seat {
    game: Game,
    live: Option<Live>,
    driver: Option<Driver>,
    idle: u32,
}

fn seats() -> Option<[Seat; 2]> {
    let mut assets = assets()?;
    let (mut ga, mut gb) = two_worlds(&mut assets);
    ga.net.hosting = true;
    (ga.prefs.install, gb.prefs.install) = (HOST, JOINER);
    let (ta, tb) = connect();
    let make = |mut game: Game, t, i: u8| {
        game.net.me = Some(PlayerSlot::new(i));
        let live = Live::new(t, &mut game, 0xC257).expect("a seat");
        net::own_seat(&mut game);
        Seat { game, live: Some(live), driver: None, idle: 0 }
    };
    Some([make(ga, ta, 0), make(gb, tb, 1)])
}

impl Seat {
    fn play(&mut self) {
        let g = &mut self.game;
        let me = g.player;
        if !g.net.outbox.is_empty() || g.net.halted.is_some() {
            return;
        }
        if turn::pending_question(g).is_some_and(|q| q.side_of(me).is_some()) {
            g.issue(cmd::AnswerBattle { answer: Answer::Decline });
        } else if turn::pending_report(g).is_some() {
            g.issue(cmd::DismissReport {});
        } else if !turn::turn_in_flight(g) && g.kingdom.realms[me as usize].ai_step < l2_kingdom::AI_STEP_DONE {
            self.idle += 1;
            if self.idle >= 30 + 25 * me as u32 {
                self.idle = 0;
                g.issue(cmd::EndTurn {});
            }
        }
    }

    fn pass(&mut self) -> bool {
        self.play();
        if let Some(live) = self.live.as_mut() {
            live.pump(&mut self.game);
        }
        let joiner_held = !self.game.net.hosting && self.game.season_save.is_some();
        net::end_session(&mut self.live, &mut self.driver, &mut self.game);
        joiner_held
    }
}

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("l2-c257-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Ablations: `game.net.hosting` in `keep_season_save` (the joiner holds
/// one too); `write_season` in `end_session` (nothing on disk); `own_seat` (the save
/// names no install); `alone` in `saves::read_path` (realm 2 waits for nobody).
#[test]
fn only_the_host_writes_the_seasons_autosave_and_it_records_the_hosts_install() {
    let Some(mut seats) = seats() else { l2_testkit::skip!("no install") };
    let dir = scratch("autosave");
    let _scope = saves::scoped_dir(&dir);
    let start = seats[0].game.turns_played;
    let mut passes = 0;
    while seats[0].game.turns_played == start {
        assert!(passes < MAX_PASSES, "no season ended");
        for s in seats.iter_mut() {
            assert!(!s.pass(), "the joiner encoded a season save");
        }
        passes += 1;
    }
    for _ in 0..5 {
        seats.iter_mut().for_each(|s| assert!(!s.pass()));
    }
    let names: Vec<String> = saves::list().into_iter().map(|e| e.name).collect();
    assert_eq!(names, vec![saves::NET_AUTOSAVES[0].to_string()], "one file, the host's");
    let path = saves::path_for(saves::NET_AUTOSAVES[0]).unwrap();
    let saved = saves::read_path(&path, Tables::DEFAULT).expect("the save loads");
    assert_eq!(saved.turns_played, start + 1, "written at the season's end");
    assert_eq!(saved.owners, vec![(1, HOST)]);
    assert!(saved.kingdom.realms[1].is_human && !saved.kingdom.realms[2].is_human, "loaded alone");
    let _ = std::fs::remove_dir_all(&dir);
}

/// C447: a battle save still waiting as the host ends the game goes under the network's name.
/// Ablation: `write_battle` in `end_session`.
#[test]
fn a_battle_save_is_written_before_the_link_goes() {
    let Some(mut seats) = seats() else { l2_testkit::skip!("no install") };
    let dir = scratch("battle");
    let _scope = saves::scoped_dir(&dir);
    let host = &mut seats[0];
    host.game.after_battle.save = Some(l2_game::save::encode(&host.game));
    host.game.leaving = Some(Leaving::ToRoom);
    host.pass();
    let names: Vec<String> = saves::list().into_iter().map(|e| e.name).collect();
    assert_eq!(names, vec![saves::NET_BATTLE_SAVES[0].to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// *Leave game*: the joiner says goodbye, and the host hands its realm to the computer
/// and plays on (C260). Ablation: the `game.leaving` check in `end_session` (nothing leaves).
#[test]
fn leave_game_closes_the_joiners_session_and_the_computer_takes_its_realm() {
    let Some(mut seats) = seats() else { l2_testkit::skip!("no install") };
    for _ in 0..60 {
        seats.iter_mut().for_each(|s| {
            s.pass();
        });
    }
    seats[1].game.leaving = Some(Leaving::Leave);
    seats[1].pass();
    assert!(seats[1].live.is_none() && !seats[1].game.net.lockstep, "the joiner is out of the game");
    for _ in 0..2_000 {
        seats[0].pass();
        if !seats[0].game.kingdom.realms[2].is_human {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let host = &seats[0];
    assert_eq!(host.live.as_ref().unwrap().session.halt_reason(), None, "the host plays on");
    assert!(!host.game.kingdom.realms[2].is_human, "the computer plays the leaver's realm");
}

/// *End game for everyone*: the host's session closes and the joiner's stops.
/// Ablation: `send_all(Halt(Ended))` in `Live::into_room`.
#[test]
fn end_game_for_everyone_stops_the_joiner() {
    let Some(mut seats) = seats() else { l2_testkit::skip!("no install") };
    for _ in 0..60 {
        seats.iter_mut().for_each(|s| {
            s.pass();
        });
    }
    seats[0].game.leaving = Some(Leaving::ToRoom);
    seats[0].pass();
    assert!(seats[0].live.is_none(), "the host's session closed");
    for _ in 0..2_000 {
        seats[1].pass();
        if seats[1].game.net.halted.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(seats[1].game.net.halted.is_some(), "the joiner was not told");
}

/// C262: every name a network game writes fits one column of the load list, with a
/// space before the next. Ablation: the old `"{host}, {season} {year}"` in
/// `leave::save_name` ("Richard, Spring 1268", 175 px of 116).
#[test]
fn a_network_saves_name_fits_one_column_of_the_load_list() {
    let Some(assets) = assets() else { l2_testkit::skip!("no install") };
    let font = assets.shell.body.as_ref().expect("the body font");
    let room = l2_game::screens::saveload::COL_W - font.width(" ");
    let mut g = Game::new(1);
    let mut names: Vec<String> = saves::NET_AUTOSAVES.iter().chain(&saves::NET_BATTLE_SAVES).chain(&saves::BATTLE_SAVES).map(|s| s.to_string()).collect();
    for year in 1268..1400 {
        for season in 1..=4 {
            (g.kingdom.season, g.kingdom.year) = (season, year);
            names.push(save_name(&g));
        }
    }
    for n in &names {
        assert!(font.width(n) <= room, "{n:?}: {} px of {room}", font.width(n));
    }
    (g.kingdom.season, g.kingdom.year) = (1, 1268);
    assert_eq!(save_name(&g), "net Spr 1268");
}
