//! Finishing before a restart, and what an operator may ask (#14, C409).

mod kit;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use l2_relay::client;
use l2_relay::protocol::{parse_answer, Answer, Request};
use l2_relay::{Config, Word, RESTARTING};

use kit::{answer, from, relay, T};

const HOST: &str = "192.0.2.7";
const JOINER: &str = "192.0.2.8";
const STRANGER: &str = "192.0.2.9";

fn proxied(rejoin: Duration) -> Config {
    Config { rejoin, ..kit::proxied() }
}

fn hosted(at: &str, ip: &str) -> (TcpStream, String) {
    let mut ctl = from(at, ip, &Request::Host);
    match answer(&mut ctl) {
        Some(Answer::Code(code)) => (ctl, code),
        other => panic!("{other:?}"),
    }
}

fn joined(at: &str, ctl: &mut TcpStream, code: &str) -> (TcpStream, TcpStream) {
    let mut joiner = from(at, JOINER, &Request::Join(code.into()));
    let Some(Answer::Join(token)) = answer(ctl) else { panic!("no JOIN") };
    let mut host_side = from(at, HOST, &Request::Accept(token));
    assert_eq!((answer(&mut joiner), answer(&mut host_side)), (Some(Answer::Ok), Some(Answer::Ok)));
    (joiner, host_side)
}

fn ask(at: &str, request: Request) -> Vec<Answer> {
    client::operate(at, &request, T).unwrap()
}

fn word(at: &str) -> Word {
    match ask(at, Request::Status)[0] {
        Answer::Status { word, .. } => word,
        ref other => panic!("{other:?}"),
    }
}

fn wait_for(at: &str, want: Word) {
    let until = Instant::now() + T;
    while word(at) != want {
        assert!(Instant::now() < until, "never {want:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Red on ablation of the `RESTARTING` return in `State::issue_code`; of
/// `self.pairs == 0` in `State::finished`.
#[test]
fn a_running_game_goes_on_while_no_new_one_gets_a_code() {
    let at = relay(proxied(Duration::ZERO));
    let (mut ctl, code) = hosted(&at, HOST);
    let (mut joiner, mut host_side) = joined(&at, &mut ctl, &code);
    ask(&at, Request::Finish);
    let no = Some(Answer::No(RESTARTING.into()));
    assert_eq!(answer(&mut from(&at, STRANGER, &Request::Host)), no);
    assert_eq!(word(&at), Word::Finishing);
    host_side.write_all(b"a tick").unwrap();
    joiner.read_exact(&mut [0u8; 6]).expect("the pair still carries bytes");
    let second = joined(&at, &mut ctl, &code);
    drop((joiner, host_side));
    assert_eq!(word(&at), Word::Finishing, "a player who came back by the old code");
    drop(second);
    wait_for(&at, Word::Done);
    ask(&at, Request::Resume);
    assert!(matches!(answer(&mut from(&at, STRANGER, &Request::Host)), Some(Answer::Code(_))));
}

/// Red on ablation of `self.codes.is_empty()`, or of the `config.rejoin` test, in
/// `State::finished`.
#[test]
fn a_dropped_player_has_time_to_come_back_and_an_empty_relay_does_not_wait() {
    let at = relay(proxied(Duration::from_secs(3600)));
    ask(&at, Request::Finish);
    assert_eq!(word(&at), Word::Done, "nobody is here");
    ask(&at, Request::Resume);
    let (mut ctl, code) = hosted(&at, HOST);
    ask(&at, Request::Finish);
    assert_eq!(word(&at), Word::Finishing, "a lobby nobody has joined yet");
    drop(joined(&at, &mut ctl, &code));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(word(&at), Word::Finishing, "the host may be waiting for the player");
    drop(ctl);
    let at = relay(proxied(Duration::from_millis(200)));
    let _lobby = hosted(&at, HOST);
    ask(&at, Request::Finish);
    wait_for(&at, Word::Done);
}

/// Red on ablation of `at.elapsed() < config.rejoin` in `State::playing`, of
/// `self.players` in `State::finished`, or of
/// either address in `session::join`'s `Joined::count`.
#[test]
fn a_player_of_a_running_game_may_host_again() {
    let at = relay(proxied(Duration::from_secs(3600)));
    let (mut ctl, code) = hosted(&at, HOST);
    let pair = joined(&at, &mut ctl, &code);
    ask(&at, Request::Finish);
    drop((pair, ctl));
    let until = Instant::now() + T;
    while !matches!(ask(&at, Request::Status)[0], Answer::Status { codes: 0, pairs: 0, .. }) {
        assert!(Instant::now() < until, "the lost host's code stayed");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(word(&at), Word::Finishing, "the relay waits for a player to host again");
    hosted(&at, JOINER);
    hosted(&at, HOST);
    assert_eq!(answer(&mut from(&at, STRANGER, &Request::Host)), Some(Answer::No(RESTARTING.into())));
}

/// Red on ablation of `self.stir()` in `State::count_pair`, `enlist` or `issue_code`.
#[test]
fn the_wait_starts_again_with_each_sign_of_a_game() {
    let rejoin = Duration::from_millis(1500);
    let at = relay(proxied(rejoin));
    let (mut ctl, code) = hosted(&at, HOST);
    let pair = joined(&at, &mut ctl, &code);
    ask(&at, Request::Finish);
    std::thread::sleep(rejoin * 11 / 10);
    drop(pair);
    std::thread::sleep(rejoin / 2);
    assert_eq!(word(&at), Word::Finishing, "counted from the pair's end");
    let _new_host = hosted(&at, JOINER);
    std::thread::sleep(rejoin * 7 / 10);
    assert_eq!(word(&at), Word::Finishing, "from the new code");
    let _knocks = from(&at, JOINER, &Request::Join(code));
    std::thread::sleep(rejoin / 2);
    assert_eq!(word(&at), Word::Finishing, "from the knock");
    wait_for(&at, Word::Done);
}

/// Red on ablation of `if operator` in `finish::answer` or `finish::report`.
#[test]
fn a_stranger_sees_the_totals_and_never_a_code() {
    let at = relay(proxied(Duration::ZERO));
    let (mut ctl, code) = hosted(&at, HOST);
    let _pair = joined(&at, &mut ctl, &code);
    let read = |request| {
        let mut said = String::new();
        from(&at, STRANGER, &request).read_to_string(&mut said).unwrap();
        said
    };
    // Four: the control connection, the two of the pair, and the one that asks.
    assert_eq!(read(Request::Status), "STATUS 1 1 4 open\n");
    assert_eq!((read(Request::Finish), read(Request::Resume)), (String::new(), String::new()));
    let own = ask(&at, Request::Status);
    assert_eq!(own[1..], [Answer::Game { code, pairs: 1, minutes: 0 }]);
    assert!(matches!(own[0], Answer::Status { word: Word::Open, .. }), "a stranger's FINISH did nothing");
}

/// Red on ablation of `!config.proxied && is_operator(peer)` in `session::run`.
#[test]
fn with_no_proxy_the_operator_is_whoever_is_on_the_machine() {
    let at = relay(Config::default());
    let (_ctl, code) = client::host(&at, T).unwrap();
    assert_eq!(ask(&at, Request::Status)[1..], [Answer::Game { code, pairs: 0, minutes: 0 }]);
}

/// Red when `check.sh` drops one of these words, or the protocol changes one.
#[test]
fn the_hourly_check_speaks_this_protocol() {
    let script = include_str!("../../../tools/relay/check.sh");
    let refused = Answer::No(RESTARTING.into()).line();
    for said in [&Request::Host.line(), &Request::Status.line(), &format!("\"{refused}\""), " finishing\")"] {
        assert!(script.contains(said), "{said}");
    }
}

/// Red on ablation of an arm of `Word::ALL`, `STATUS` or `GAME` in `parse_answer`.
#[test]
fn the_lines_read_back_as_written() {
    for (word, text) in [(Word::Open, "open"), (Word::Finishing, "finishing"), (Word::Done, "done")] {
        let status = Answer::Status { codes: 256, pairs: 1024, connections: 9000, word };
        assert_eq!(status.line(), format!("STATUS 256 1024 9000 {text}"));
        assert!(status.line().len() < l2_relay::LINE_MAX);
        assert_eq!(parse_answer(&status.line()), Some(status));
    }
    let game = Answer::Game { code: "ABCDEF".into(), pairs: 4, minutes: 61 };
    assert_eq!(parse_answer(&game.line()), Some(game));
    assert_eq!(parse_answer("STATUS 1 1 4"), None);
    assert_eq!(parse_answer("GAME ABCDEF 1 2 3"), None);
}
