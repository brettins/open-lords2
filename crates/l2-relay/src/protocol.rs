//! The handshake lines of protocol v1 (C254). ASCII, `\n`-terminated, at most
//! [`LINE_MAX`] bytes; after `OK` the connection carries the game's own bytes.

use std::io::{self, ErrorKind, Read, Write};
use std::net::IpAddr;

/// 32 symbols, 5 bits each: no `0`/`O`, no `1`/`I` (C254).
pub const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
pub const CODE_LEN: usize = 6;
pub const TOKEN_LEN: usize = 8;
/// 80 bits: who holds it may take the code over (C403).
pub const KEY_LEN: usize = 16;
pub const LINE_MAX: usize = 64;
pub const VERSION: u32 = 1;
/// A PROXY protocol v1 line, its `\r\n` included, is at most 107 bytes (haproxy
/// `proxy-protocol.txt` §2.1).
pub const PROXY_LINE_MAX: usize = 107;
/// At most this many joiners waiting on one code: the game seats 5 (C254).
pub const MAX_WAITING: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Host,
    Join(String),
    Accept(String),
    /// A code and its [`Answer::Key`]: the host is gone and this one goes on (C403).
    Take(String, String),
    /// `[D]` C403: on a control connection, a new key, since a player who holds the old one will not take over.
    NewKey,
    Ping,
    Pong,
    /// The operator's three (C409).
    Status,
    Finish,
    Resume,
}

/// Whether the relay gives out codes; `Done` when a restart ends no game (C409).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    Open,
    Finishing,
    Done,
}

impl Word {
    const ALL: [(Word, &'static str); 3] = [(Word::Open, "open"), (Word::Finishing, "finishing"), (Word::Done, "done")];

    fn text(self) -> &'static str {
        Word::ALL.iter().find(|(w, _)| *w == self).map_or("", |(_, t)| t)
    }

    fn parse(text: &str) -> Option<Word> {
        Word::ALL.iter().find(|(_, t)| *t == text).map(|(w, _)| *w)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Ok,
    Code(String),
    Join(String),
    /// After `CODE`, on a line of its own: v0.4.0 reads `CODE` alone and skips lines it does not know (C403).
    Key(String),
    No(String),
    Ping,
    Pong,
    Status { codes: usize, pairs: usize, connections: usize, word: Word },
    /// One live code, how many are joined by it, and its age in minutes (C409).
    Game { code: String, pairs: usize, minutes: u64 },
}

fn in_alphabet(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|b| ALPHABET.contains(&b))
}

/// `text` trimmed and upper-cased when it is [`CODE_LEN`] symbols of
/// [`ALPHABET`]; an address never is, having a `.` or a `:` (C254).
pub fn as_code(text: &str) -> Option<String> {
    let code = text.trim().to_ascii_uppercase();
    in_alphabet(&code, CODE_LEN).then_some(code)
}

pub fn is_token(text: &str) -> bool {
    in_alphabet(text, TOKEN_LEN)
}

pub fn parse_request(line: &str) -> Option<Request> {
    let mut words = line.split(' ');
    let verb = words.next()?;
    let version_ok = |v: Option<&str>| v.and_then(|v| v.parse::<u32>().ok()) == Some(VERSION);
    let request = match verb {
        "PING" => Request::Ping,
        "PONG" => Request::Pong,
        "KEY" => Request::NewKey,
        "HOST" if version_ok(words.next()) => Request::Host,
        "STATUS" if version_ok(words.next()) => Request::Status,
        "FINISH" if version_ok(words.next()) => Request::Finish,
        "RESUME" if version_ok(words.next()) => Request::Resume,
        "JOIN" if version_ok(words.next()) => Request::Join(as_code(words.next()?)?),
        "ACCEPT" if version_ok(words.next()) => {
            let token = words.next()?;
            if !is_token(token) {
                return None;
            }
            Request::Accept(token.to_string())
        }
        "TAKE" if version_ok(words.next()) => {
            let code = as_code(words.next()?)?;
            Request::Take(code, words.next().filter(|k| in_alphabet(k, KEY_LEN))?.to_string())
        }
        _ => return None,
    };
    words.next().is_none().then_some(request)
}

/// The client a PROXY protocol v1 line names (`proxy-protocol.txt` §2.1), which
/// fly.io's `proxy_proto` handler sends first (#14). `None` for `UNKNOWN` too:
/// a client nobody can name cannot be counted.
pub fn parse_proxy(line: &str) -> Option<IpAddr> {
    let mut words = line.split(' ');
    if words.next() != Some("PROXY") {
        return None;
    }
    let family = words.next()?;
    let client: IpAddr = words.next()?.parse().ok()?;
    let known = matches!((family, client), ("TCP4", IpAddr::V4(_)) | ("TCP6", IpAddr::V6(_)));
    (known && words.count() == 3).then_some(client)
}

fn words<const N: usize>(text: &str) -> Option<[&str; N]> {
    text.split(' ').collect::<Vec<_>>().try_into().ok()
}

pub fn parse_answer(line: &str) -> Option<Answer> {
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    Some(match verb {
        "OK" if rest.is_empty() => Answer::Ok,
        "PING" if rest.is_empty() => Answer::Ping,
        "PONG" if rest.is_empty() => Answer::Pong,
        "CODE" => Answer::Code(as_code(rest)?),
        "JOIN" if is_token(rest) => Answer::Join(rest.to_string()),
        "KEY" if in_alphabet(rest, KEY_LEN) => Answer::Key(rest.to_string()),
        "NO" => Answer::No(rest.to_string()),
        "STATUS" => {
            let [codes, pairs, connections, word] = words(rest)?;
            Answer::Status {
                codes: codes.parse().ok()?,
                pairs: pairs.parse().ok()?,
                connections: connections.parse().ok()?,
                word: Word::parse(word)?,
            }
        }
        "GAME" => {
            let [code, pairs, minutes] = words(rest)?;
            Answer::Game { code: as_code(code)?, pairs: pairs.parse().ok()?, minutes: minutes.parse().ok()? }
        }
        _ => return None,
    })
}

impl Answer {
    pub fn line(&self) -> String {
        match self {
            Answer::Ok => "OK".into(),
            Answer::Code(c) => format!("CODE {c}"),
            Answer::Join(t) => format!("JOIN {t}"),
            Answer::Key(k) => format!("KEY {k}"),
            Answer::No(why) => format!("NO {why}"),
            Answer::Ping => "PING".into(),
            Answer::Pong => "PONG".into(),
            Answer::Status { codes, pairs, connections, word } => {
                format!("STATUS {codes} {pairs} {connections} {}", word.text())
            }
            Answer::Game { code, pairs, minutes } => format!("GAME {code} {pairs} {minutes}"),
        }
    }
}

impl Request {
    pub fn line(&self) -> String {
        match self {
            Request::Host => format!("HOST {VERSION}"),
            Request::Join(c) => format!("JOIN {VERSION} {c}"),
            Request::Accept(t) => format!("ACCEPT {VERSION} {t}"),
            Request::Take(c, k) => format!("TAKE {VERSION} {c} {k}"),
            Request::Ping => "PING".into(),
            Request::Pong => "PONG".into(),
            Request::NewKey => "KEY".into(),
            Request::Status => format!("STATUS {VERSION}"),
            Request::Finish => format!("FINISH {VERSION}"),
            Request::Resume => format!("RESUME {VERSION}"),
        }
    }
}

/// One byte at a time: the bytes after `OK`'s `\n` are the game's (C254).
/// Over [`LINE_MAX`] without a `\n` is `InvalidData` (C254: a 64-byte line limit).
pub fn read_line(from: &mut impl Read) -> io::Result<String> {
    read_line_within(from, LINE_MAX)
}

pub fn read_line_within(from: &mut impl Read, max: usize) -> io::Result<String> {
    let mut line = Vec::with_capacity(max);
    let mut byte = [0u8; 1];
    loop {
        match from.read(&mut byte) {
            Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
            Ok(_) if byte[0] == b'\n' => break,
            Ok(_) => line.push(byte[0]),
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
        if line.len() >= max {
            return Err(io::Error::new(ErrorKind::InvalidData, "line too long"));
        }
    }
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    String::from_utf8(line).map_err(|_| io::Error::new(ErrorKind::InvalidData, "not ASCII"))
}

pub fn write_line(to: &mut impl Write, line: &str) -> io::Result<()> {
    let mut bytes = line.as_bytes().to_vec();
    bytes.push(b'\n');
    to.write_all(&bytes)?;
    to.flush()
}

/// Whole lines out of a non-blocking stream's bytes; `None` past [`LINE_MAX`] (C254).
pub fn split_lines(buffer: &mut Vec<u8>) -> Option<Vec<String>> {
    let mut lines = Vec::new();
    while let Some(end) = buffer.iter().position(|&b| b == b'\n') {
        if end >= LINE_MAX {
            return None;
        }
        let mut line: Vec<u8> = buffer.drain(..=end).collect();
        line.pop();
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        lines.push(String::from_utf8_lossy(&line).into_owned());
    }
    (buffer.len() < LINE_MAX).then_some(lines)
}
