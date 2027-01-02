//! What the relay's tests share: a relay in this process, and a
//! client whose address a PROXY line names (#14).
// `relay.rs` is a crate of its own and uses `T` and `relay` only (#14).
#![allow(dead_code)]

use std::io::Write;
use std::net::TcpStream;
use std::time::Duration;

use l2_relay::client;
use l2_relay::protocol::{parse_answer, read_line, Answer, Request};
use l2_relay::{Config, Relay};

pub const T: Duration = Duration::from_secs(5);

pub fn relay(config: Config) -> String {
    let relay = Relay::bind("127.0.0.1:0").expect("a loopback port");
    let at = relay.local_addr().unwrap().to_string();
    relay.with_config(Config { log: false, ..config }).spawn();
    at
}

pub fn proxied() -> Config {
    Config { proxied: true, ..Config::default() }
}

/// What fly.io's proxy puts in front of a client's own bytes.
pub fn from(at: &str, ip: &str, request: &Request) -> TcpStream {
    let mut stream = client::open(at, T).unwrap();
    let family = if ip.contains(':') { "TCP6" } else { "TCP4" };
    write!(stream, "PROXY {family} {ip} {ip} 50000 4714\r\n{}\n", request.line()).unwrap();
    stream
}

fn line(stream: &mut TcpStream) -> Option<Answer> {
    parse_answer(&read_line(stream).ok()?)
}

/// The next answer but the `KEY` a host is told first (C403).
pub fn answer(stream: &mut TcpStream) -> Option<Answer> {
    line(stream).and_then(|a| if matches!(a, Answer::Key(_)) { line(stream) } else { Some(a) })
}

pub fn key(ctl: &mut TcpStream) -> String {
    match line(ctl) {
        Some(Answer::Key(k)) => k,
        other => panic!("{other:?}"),
    }
}
