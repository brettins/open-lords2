//! GitHub's two answers, over plain HTTP: the release list and one file.
#![allow(dead_code)] // each test file uses a part

use l2_update::Source;
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Answer {
    Whole,
    /// Right length, one byte different.
    Changed,
    Cut,
    CutWithoutLength,
    Longer,
    Missing,
    Slow,
}

pub struct Server {
    port: u16,
    answer: Arc<Mutex<Answer>>,
    asked: Arc<AtomicUsize>,
}

impl Server {
    pub fn new(file: impl AsRef<[u8]>, answer: Answer) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let s = Server { port, answer: Arc::new(Mutex::new(answer)), asked: Arc::default() };
        let (answer, asked, file) = (s.answer.clone(), s.asked.clone(), file.as_ref().to_vec());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (answer, file) = (*answer.lock().unwrap(), file.clone());
                let asked = asked.clone();
                std::thread::spawn(move || {
                    let _ = serve(stream, port, &file, answer);
                    asked.fetch_add(1, SeqCst);
                });
            }
        });
        s
    }

    /// An address nothing listens on.
    pub fn closed() -> Server {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        Server { port, answer: Arc::new(Mutex::new(Answer::Whole)), asked: Arc::default() }
    }

    pub fn source(&self) -> Source {
        Source::local(&format!("http://127.0.0.1:{}", self.port)).unwrap()
    }

    pub fn now(&self, answer: Answer) {
        *self.answer.lock().unwrap() = answer;
    }

    pub fn heard(&self, n: usize) {
        while self.asked.load(SeqCst) < n {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn serve(mut to: TcpStream, port: u16, file: &[u8], answer: Answer) -> std::io::Result<()> {
    let mut lines = BufReader::new(to.try_clone()?).lines();
    let first = lines.next().unwrap()?;
    while lines.next().is_some_and(|l| l.is_ok_and(|l| !l.is_empty())) {}
    // GitHub's `latest` is never a pre-release; the list has them.
    let list = first.starts_with("GET /repo/releases?");
    if list || first.starts_with("GET /repo/releases/latest ") {
        let digest: String = Sha256::digest(file).iter().map(|b| format!("{b:02x}")).collect();
        let names = ["Open-Lords2-v0.4.2-x86_64.AppImage", "open-lords2-v0.4.2-windows-portable.zip", "open-lords2-v0.4.2-setup.exe", "open-lords2-v0.4.2-macos.dmg"];
        let assets = names.map(|name| {
            let size = file.len();
            format!(r#"{{"name":"{name}","size":{size},"digest":"sha256:{digest}","browser_download_url":"http://127.0.0.1:{port}/files/v0.4.2/{name}"}}"#)
        });
        let body = format!(r#"{{"tag_name":"v0.4.2","draft":false,"assets":[{}]}}"#, assets.join(","));
        let early = body.replace(r#""tag_name":"v0.4.2""#, r#""tag_name":"v0.4.3-rc.1","prerelease":true"#);
        let body = if list { format!("[{early},{body}]") } else { body };
        return write!(to, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    }
    let head = |n: usize| format!("HTTP/1.1 200 OK\r\nContent-Length: {n}\r\nConnection: close\r\n\r\n");
    let (len, half) = (file.len(), &file[..file.len() / 2]);
    match answer {
        Answer::Missing => to.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
        Answer::Whole => to.write_all(&[head(len).as_bytes(), file].concat()),
        Answer::Changed => {
            let mut other = file.to_vec();
            other[len - 1] ^= 1;
            to.write_all(&[head(len).as_bytes(), &other].concat())
        }
        Answer::Cut => to.write_all(&[head(len).as_bytes(), half].concat()),
        Answer::CutWithoutLength => to.write_all(&[b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n", half].concat()),
        Answer::Longer => to.write_all(&[head(len + 1).as_bytes(), file, b"#"].concat()),
        Answer::Slow => {
            to.write_all(head(len).as_bytes())?;
            for piece in file.chunks(16 << 10) {
                to.write_all(piece)?;
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(())
        }
    }
}
