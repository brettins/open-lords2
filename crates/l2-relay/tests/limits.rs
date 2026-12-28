//! What one address may take, against an in-process relay (#14). A PROXY line
//! stands in for the many addresses a loopback test does not have.

use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use l2_relay::client::{self, Fault};
use l2_relay::protocol::{parse_answer, parse_proxy, read_line, write_line, Answer, Request};
use l2_relay::{Config, Relay, CODES_PER_IP};

const T: Duration = Duration::from_secs(5);

fn relay(config: Config) -> String {
    let relay = Relay::bind("127.0.0.1:0").expect("a loopback port");
    let at = relay.local_addr().unwrap().to_string();
    relay.with_config(Config { log: false, ..config }).spawn();
    at
}

fn proxied() -> Config {
    Config { proxied: true, ..Config::default() }
}

/// What fly.io's proxy puts in front of a client's own bytes.
fn from(at: &str, ip: &str, request: &Request) -> TcpStream {
    let mut stream = client::open(at, T).unwrap();
    let family = if ip.contains(':') { "TCP6" } else { "TCP4" };
    write!(stream, "PROXY {family} {ip} {ip} 50000 4714\r\n{}\n", request.line()).unwrap();
    stream
}

fn answer(stream: &mut TcpStream) -> Option<Answer> {
    parse_answer(&read_line(stream).ok()?)
}

/// Ended by the relay, with or without a `NO` first: the `NO` is lost when the
/// client's own line is still unread at the close.
fn closed(stream: &mut TcpStream) -> bool {
    let mut said = Vec::new();
    let end = stream.read_to_end(&mut said);
    let timed_out = end.is_err_and(|e| matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut));
    !timed_out && (said.is_empty() || said.starts_with(b"NO "))
}

/// Red on ablation of the `codes_per_ip` test in `State::issue_code`.
#[test]
fn one_address_gets_four_codes_and_the_next_address_still_gets_one() {
    let at = relay(proxied());
    let mut held: Vec<_> = (0..CODES_PER_IP).map(|_| from(&at, "192.0.2.7", &Request::Host)).collect();
    assert!(held.iter_mut().all(|s| matches!(answer(s), Some(Answer::Code(_)))));
    let no = Some(Answer::No("too many games from your address".into()));
    assert_eq!(answer(&mut from(&at, "192.0.2.7", &Request::Host)), no);
    assert!(matches!(answer(&mut from(&at, "192.0.2.8", &Request::Host)), Some(Answer::Code(_))));
    drop(held.pop());
    let until = Instant::now() + T;
    while answer(&mut from(&at, "192.0.2.7", &Request::Host)) == no {
        assert!(Instant::now() < until, "a closed game's place never came back");
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Red on ablation of the `codes_per_ip` test in `State::issue_code`, with no proxy in front.
#[test]
fn the_limit_holds_for_a_direct_connection() {
    let at = relay(Config::default());
    let _held: Vec<_> = (0..CODES_PER_IP).map(|_| client::host(&at, T).unwrap()).collect();
    match client::host(&at, T) {
        Err(Fault::Refused(why)) => assert_eq!(why, "too many games from your address"),
        other => panic!("{other:?}"),
    }
}

/// Red on ablation of `self.codes.len() >= config.codes()` in `State::issue_code`.
#[test]
fn lone_hosts_leave_two_thirds_of_the_connections_to_joiners() {
    let at = relay(Config { connections: 9, ..proxied() });
    let mut held: Vec<_> = (1..=3).map(|n| from(&at, &format!("192.0.2.{n}"), &Request::Host)).collect();
    assert!(held.iter_mut().all(|s| matches!(answer(s), Some(Answer::Code(_)))));
    let mut fourth = from(&at, "192.0.2.4", &Request::Host);
    assert_eq!(answer(&mut fourth), Some(Answer::No("too many games".into())));
}

/// Red on ablation of `holder.open >= config.connections_per_ip` in `Pass::admit`.
#[test]
fn half_open_connections_of_one_address_do_not_shut_out_another() {
    let at = relay(Config { refill: Duration::ZERO, ..Config { connections_per_ip: 3, ..proxied() } });
    let open = |ip: &str| {
        let mut s = client::open(&at, T).unwrap();
        write_line(&mut s, &format!("PROXY TCP4 {ip} {ip} 50000 4714\r")).unwrap();
        s
    };
    // [V] `Relay::serve` gives each connection a thread, so any of the four can be the one counted last.
    let mut half: Vec<_> = (0..4).map(|_| open("192.0.2.7")).collect();
    half.iter().for_each(|s| s.set_read_timeout(Some(Duration::from_millis(50))).unwrap());
    let until = Instant::now() + T;
    while !half.iter_mut().any(closed) {
        assert!(Instant::now() < until, "a fourth half-open handshake");
    }
    assert!(matches!(answer(&mut from(&at, "192.0.2.8", &Request::Host)), Some(Answer::Code(_))));
}

/// Red when `session::accept` drops its `pass` instead of sending it: the pair
/// then counts as one connection, not two.
#[test]
fn a_paired_game_keeps_both_its_places() {
    let at = relay(Config { connections_per_ip: 3, refill: Duration::ZERO, ..Config::default() });
    let (mut ctl, code) = client::host(&at, T).unwrap();
    let joining = {
        let at = at.clone();
        std::thread::spawn(move || client::join(&at, &code, T, T))
    };
    let Some(Answer::Join(token)) = answer(&mut ctl) else { panic!("no JOIN") };
    let host_side = client::accept(&at, &token, T).unwrap();
    let joiner_side = joining.join().unwrap().unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let no = Some(Answer::No("too many connections from your address".into()));
    assert_eq!(answer(&mut client::open(&at, T).unwrap()), no, "control, JOIN and ACCEPT are three");
    drop((host_side, joiner_side));
    let until = Instant::now() + T;
    while !matches!(client::join(&at, "ZZZZZZ", T, T), Err(Fault::Refused(_))) {
        assert!(Instant::now() < until, "a closed pair kept its places");
    }
}

/// Red on ablation of `last().elapsed() >= idle` in `pipe::copy` (made `false`:
/// never closed; made `true`: closed while one side still talks).
#[test]
fn a_pair_silent_both_ways_is_closed_and_one_that_talks_is_not() {
    let at = relay(Config { idle: Duration::from_millis(400), ..Config::default() });
    let (mut ctl, code) = client::host(&at, T).unwrap();
    let joining = {
        let at = at.clone();
        std::thread::spawn(move || client::join(&at, &code, T, T))
    };
    let Some(Answer::Join(token)) = answer(&mut ctl) else { panic!("no JOIN") };
    let mut host_side = client::accept(&at, &token, T).unwrap();
    let mut joiner_side = joining.join().unwrap().unwrap();
    for _ in 0..12 {
        host_side.write_all(b"x").unwrap();
        joiner_side.read_exact(&mut [0u8; 1]).expect("one side talking keeps the pair");
        std::thread::sleep(Duration::from_millis(100));
    }
    joiner_side.set_read_timeout(Some(T)).unwrap();
    assert!(closed(&mut joiner_side));
}

/// Red on ablation of `Hurried` (`read_line(&mut stream)` under one read timeout).
#[test]
fn a_line_dripped_a_byte_at_a_time_runs_out_of_time() {
    let at = relay(Config { handshake: Duration::from_millis(400), ..Config::default() });
    let mut slow = client::open(&at, T).unwrap();
    let t0 = Instant::now();
    while slow.write_all(b"A").is_ok() {
        assert!(t0.elapsed() < Duration::from_secs(3), "still open");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Red on ablation of `parse_proxy`'s `known`, or its `words.count() == 3`.
#[test]
fn the_proxy_line() {
    let ip = |s: &str| Some(s.parse().unwrap());
    assert_eq!(parse_proxy("PROXY TCP4 192.0.2.7 198.51.100.1 50000 4714"), ip("192.0.2.7"));
    assert_eq!(parse_proxy("PROXY TCP6 2001:db8::7 2001:db8::1 50000 4714"), ip("2001:db8::7"));
    assert_eq!(parse_proxy("PROXY TCP4 2001:db8::7 2001:db8::1 50000 4714"), None);
    assert_eq!(parse_proxy("PROXY TCP4 192.0.2.7"), None);
    assert_eq!(parse_proxy("PROXY UNKNOWN"), None);
    assert_eq!(parse_proxy("HOST 1"), None);
}

/// Red on ablation of `parse_proxy(&line)` in `session::run`: a client that comes
/// round the proxy, and one that names itself with no proxy there.
#[test]
fn a_connection_without_the_expected_first_line_is_closed() {
    let mut bare = client::open(&relay(proxied()), T).unwrap();
    write_line(&mut bare, "HOST 1").unwrap();
    assert!(closed(&mut bare));
    assert!(closed(&mut from(&relay(Config::default()), "192.0.2.7", &Request::Host)));
}

/// Red on ablation of `CONNECTIONS_PER_IP` below 9: five seats behind one router.
#[test]
fn a_full_game_fits_one_address() {
    let at = relay(Config::default());
    let (mut ctl, code) = client::host(&at, T).unwrap();
    let mut seats = Vec::new();
    for _ in 0..4 {
        let (at2, code) = (at.clone(), code.clone());
        let joining = std::thread::spawn(move || client::join(&at2, &code, T, T));
        let Some(Answer::Join(token)) = answer(&mut ctl) else { panic!("no JOIN") };
        seats.push((client::accept(&at, &token, T).unwrap(), joining.join().unwrap().unwrap()));
    }
}
