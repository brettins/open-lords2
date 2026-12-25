//! Bytes both ways between a paired joiner and host (C254): one 64 KiB buffer
//! per direction, `write_all` before the next read, so nothing more is held.

use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::protocol::{write_line, Answer};

const BUFFER: usize = 64 * 1024;

/// `OK` to both, then copy until either side closes (C254) or both are
/// silent for `idle` (#14).
pub(crate) fn pair(mut a: TcpStream, mut b: TcpStream, idle: Duration) {
    for s in [&mut a, &mut b] {
        let _ = s.set_read_timeout(Some(idle));
        let _ = s.set_write_timeout(None);
    }
    let ok = Answer::Ok.line();
    if write_line(&mut a, &ok).is_err() || write_line(&mut b, &ok).is_err() {
        return;
    }
    let (Ok(a2), Ok(b2)) = (a.try_clone(), b.try_clone()) else { return };
    let heard = Arc::new(Mutex::new(Instant::now()));
    let heard2 = heard.clone();
    // `Builder` returns the refusal `thread::spawn` panics on (#14).
    let Ok(back) = std::thread::Builder::new().spawn(move || copy(b2, a2, idle, &heard2)) else { return };
    copy(a, b, idle, &heard);
    let _ = back.join();
}

fn copy(mut from: TcpStream, mut to: TcpStream, idle: Duration, heard: &Mutex<Instant>) {
    let last = || heard.lock().unwrap_or_else(|e| e.into_inner());
    let mut buffer = vec![0u8; BUFFER];
    loop {
        let read = match from.read(&mut buffer) {
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                if last().elapsed() >= idle {
                    break;
                }
                continue;
            }
            // `signal(7)`: a read under `SO_RCVTIMEO` is not restarted after SIGCONT (#14).
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        *last() = Instant::now();
        if let Err(e) = to.write_all(&buffer[..read]) {
            if e.kind() != ErrorKind::Interrupted {
                break;
            }
        }
    }
    let _ = from.shutdown(Shutdown::Both);
    let _ = to.shutdown(Shutdown::Both);
}
