//! One connection's life (C254): its first line decides whether it is a host's
//! control connection, a joiner, or a host's ACCEPT.

use std::io::{self, ErrorKind, Read};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use crate::finish::{answer, is_operator};
use crate::limits::{source, Pass};
use crate::protocol::{
    parse_proxy, parse_request, read_line, read_line_within, write_line, Answer, Request, LINE_MAX, PROXY_LINE_MAX,
};
use crate::server::{log, Config, HostSide, Joined, Shared};

/// A stream that must have said its line by `until`: a read timeout alone
/// restarts with every byte (#14).
struct Hurried<'a> {
    stream: &'a TcpStream,
    until: Instant,
}

impl Read for Hurried<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(ErrorKind::TimedOut.into());
        }
        self.stream.set_read_timeout(Some(left))?;
        self.stream.read(into)
    }
}

/// `pass` lives as long as the connection. One past its address's limits is
/// refused before its request line is read (#14).
pub(crate) fn run(mut stream: TcpStream, peer: SocketAddr, mut pass: Pass, shared: Shared, config: Config) {
    let _ = stream.set_nodelay(true);
    // A client that never reads would hold a writer, and a host's lock, for good (#14).
    let _ = stream.set_write_timeout(Some(config.handshake));
    let mut hurried = Hurried { stream: &stream, until: Instant::now() + config.handshake };
    let ip = if config.proxied {
        let Ok(line) = read_line_within(&mut hurried, PROXY_LINE_MAX) else { return };
        match (parse_proxy(&line), parse_request(&line)) {
            (Some(ip), _) => ip,
            (None, Some(request)) if is_operator(peer) => {
                return answer(&mut stream, &request, true, pass.open(), &shared, &config)
            }
            _ => return,
        }
    } else {
        peer.ip()
    };
    if !pass.admit(source(ip), &config, Instant::now()) {
        return refuse(&mut stream, "too many connections from your address");
    }
    let Ok(line) = read_line(&mut hurried) else { return };
    match parse_request(&line) {
        Some(Request::Host) => host(stream, ip, shared, config),
        Some(Request::Join(code)) => join(stream, ip, code, shared, config),
        Some(Request::Accept(token)) => accept(stream, pass, token, shared),
        Some(request) => {
            let operator = !config.proxied && is_operator(peer);
            answer(&mut stream, &request, operator, pass.open(), &shared, &config)
        }
        None => {}
    }
}

fn refuse(stream: &mut TcpStream, why: &str) {
    let _ = write_line(stream, &Answer::No(why.into()).line());
}

/// C254: PING is answered PONG, an idle host is pinged every `config.ping`
/// (20 s), a silent one dropped after `config.silence` (90 s), and the code
/// lives exactly as long as this connection.
fn host(mut stream: TcpStream, ip: IpAddr, shared: Shared, config: Config) {
    let Ok(writer) = stream.try_clone() else { return };
    let ctl = std::sync::Arc::new(std::sync::Mutex::new(writer));
    let issued = shared.lock().map(|mut s| s.issue_code(ctl.clone(), source(ip), &config));
    let code = match issued {
        Ok(Ok(code)) => code,
        Ok(Err(why)) => {
            log(&config, &format!("no code to {}: {why}", ip.to_canonical()));
            return refuse(&mut stream, why);
        }
        Err(_) => return,
    };
    let said = ctl.lock().map(|mut w| write_line(&mut *w, &Answer::Code(code.clone()).line()));
    if !matches!(said, Ok(Ok(()))) {
        retire(&shared, &code);
        return;
    }
    log(&config, &format!("code issued {code} to {}", ip.to_canonical()));
    let tick = (config.ping / 2).clamp(Duration::from_millis(10), Duration::from_secs(1));
    let _ = stream.set_read_timeout(Some(tick));
    let (mut heard, mut sent) = (Instant::now(), Instant::now());
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        match stream.read(&mut byte) {
            Ok(0) => break,
            Ok(_) => {
                heard = Instant::now();
                if byte[0] != b'\n' {
                    line.push(byte[0]);
                    if line.len() >= LINE_MAX {
                        break;
                    }
                    continue;
                }
                let text = String::from_utf8_lossy(&line).trim_end_matches('\r').to_string();
                line.clear();
                match parse_request(&text) {
                    Some(Request::Ping) => {
                        let pong = ctl.lock().map(|mut w| write_line(&mut *w, &Answer::Pong.line()));
                        if !matches!(pong, Ok(Ok(()))) {
                            break;
                        }
                    }
                    Some(Request::Pong) => {}
                    _ => break,
                }
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
        if heard.elapsed() >= config.silence {
            break;
        }
        if heard.elapsed() >= config.ping && sent.elapsed() >= config.ping {
            let ping = ctl.lock().map(|mut w| write_line(&mut *w, &Answer::Ping.line()));
            if !matches!(ping, Ok(Ok(()))) {
                break;
            }
            sent = Instant::now();
        }
    }
    retire(&shared, &code);
    log(&config, &format!("close {code}"));
}

fn retire(shared: &Shared, code: &str) {
    if let Ok(mut s) = shared.lock() {
        s.retire_code(code);
    }
}

/// C254: `JOIN <token>` goes down the host's control connection; no ACCEPT
/// within `config.answer` (10 s) is `NO host did not answer`.
fn join(mut stream: TcpStream, ip: IpAddr, code: String, shared: Shared, config: Config) {
    let enlisted = shared.lock().map(|mut s| s.enlist(&code));
    let enlisted = match enlisted {
        Ok(Ok(e)) => e,
        Ok(Err(why)) => return refuse(&mut stream, why),
        Err(_) => return,
    };
    log(&config, &format!("join {code}"));
    let told = enlisted.ctl.lock().map(|mut w| write_line(&mut *w, &Answer::Join(enlisted.token.clone()).line()));
    if !matches!(told, Ok(Ok(()))) {
        claim(&shared, &enlisted.token);
        return refuse(&mut stream, "host did not answer");
    }
    match enlisted.wait.recv_timeout(config.answer) {
        Ok((host_side, _pass)) => {
            let _joined = Joined::count(&shared, &code, [source(ip), enlisted.source], &config);
            log(&config, &format!("pair {code}"));
            crate::pipe::pair(stream, host_side, config.idle);
            log(&config, &format!("close pair {code}"));
        }
        Err(RecvTimeoutError::Timeout) => {
            claim(&shared, &enlisted.token);
            refuse(&mut stream, "host did not answer");
        }
        Err(RecvTimeoutError::Disconnected) => refuse(&mut stream, "host left"),
    }
}

fn claim(shared: &Shared, token: &str) -> Option<std::sync::mpsc::Sender<HostSide>> {
    shared.lock().ok()?.claim(token)
}

fn accept(mut stream: TcpStream, pass: Pass, token: String, shared: Shared) {
    match claim(&shared, &token) {
        Some(hand) => {
            let _ = hand.send((stream, pass));
        }
        None => refuse(&mut stream, "unknown token"),
    }
}
