//! `l2-relay` (C254). One line per event on stdout; never a game byte.

use std::process::ExitCode;
use std::time::Duration;

use l2_relay::client;
use l2_relay::protocol::{Answer, Request};
use l2_relay::{Config, Relay, Word, CONNECTIONS, SMALLEST_GAME};

const DEFAULT_LISTEN: &str = "0.0.0.0:4714";
const DEFAULT_ASK: &str = "127.0.0.1:4714";
const TIMEOUT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_secs(5);

fn usage() -> ! {
    eprintln!(
        "usage: l2-relay [--listen <addr:port>] [--connections <n>] [--proxy-protocol]\n\
         \x20      l2-relay --status | --finish | --resume [<addr:port>]\n\
         --listen          default {DEFAULT_LISTEN}\n\
         --connections     open at once, a thread each; default {CONNECTIONS}\n\
         --proxy-protocol  a proxy in front sends a PROXY v1 line (tools/relay/README.md)\n\
         These ask a relay that is running, default {DEFAULT_ASK}:\n\
         --status          whether it is up and how many games it holds; on its own machine, the codes too\n\
         --finish          give out no new codes, and wait here until no game is left\n\
         --resume          give out codes again"
    );
    std::process::exit(2)
}

fn count(text: &str) -> usize {
    text.parse().ok().filter(|&n| n >= SMALLEST_GAME).unwrap_or_else(|| usage())
}

fn main() -> ExitCode {
    let mut listen = DEFAULT_LISTEN.to_string();
    let mut config = Config::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let request = match arg.as_str() {
            "--listen" => {
                listen = args.next().unwrap_or_else(|| usage());
                continue;
            }
            "--connections" => {
                config.connections = count(&args.next().unwrap_or_else(|| usage()));
                continue;
            }
            "--proxy-protocol" => {
                config.proxied = true;
                continue;
            }
            "--status" => Request::Status,
            "--finish" => Request::Finish,
            "--resume" => Request::Resume,
            _ => usage(),
        };
        return operate(&args.next().unwrap_or(DEFAULT_ASK.into()), &request);
    }
    let relay = match Relay::bind(&listen) {
        Ok(r) => r.with_config(config),
        Err(e) => {
            eprintln!("l2-relay: cannot listen on {listen}: {e}");
            return ExitCode::FAILURE;
        }
    };
    #[cfg(unix)]
    term::finish_first(relay.handle());
    if let Err(e) = relay.serve() {
        eprintln!("l2-relay: {e}");
    }
    ExitCode::FAILURE
}

/// Prints each change until the relay is [`Word::Done`], for `--finish` (C409).
fn operate(at: &str, request: &Request) -> ExitCode {
    let mut shown = String::new();
    // `FINISH` once: sent again it would undo a `--resume` (C409).
    let mut say = request;
    loop {
        let answers = match client::operate(at, say, TIMEOUT) {
            Ok(answers) => answers,
            Err(e) => {
                eprintln!("l2-relay: {at}: {e}");
                return ExitCode::FAILURE;
            }
        };
        let text = answers.iter().map(words).collect::<Vec<_>>().join("\n");
        if text != shown {
            println!("{text}");
            shown = text;
        }
        let word = answers.iter().find_map(|a| match a {
            Answer::Status { word, .. } => Some(*word),
            _ => None,
        });
        match (request, word) {
            (Request::Finish, Some(Word::Finishing)) => {
                say = &Request::Status;
                std::thread::sleep(POLL);
            }
            (Request::Finish, Some(Word::Open)) => {
                eprintln!("l2-relay: {at} was told to take new games again");
                return ExitCode::FAILURE;
            }
            (_, Some(_)) => return ExitCode::SUCCESS,
            (_, None) => return ExitCode::FAILURE,
        }
    }
}

fn words(answer: &Answer) -> String {
    match answer {
        Answer::Status { codes, pairs, connections, word } => {
            let word = match word {
                Word::Open => "up, taking new games",
                Word::Finishing => "up, finishing, no new games",
                Word::Done => "finished, safe to restart",
            };
            format!("{word}. Codes: {codes}, joined: {pairs}, connections: {connections}")
        }
        Answer::Game { code, pairs, minutes } => format!("  {code}  {pairs} joined, {minutes} min"),
        other => other.line(),
    }
}

/// SIGTERM, which systemd, Docker and `fly.toml`'s `kill_signal` send first: finish, then exit (C409).
#[cfg(unix)]
mod term {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    const SIGTERM: i32 = 15;
    const LOOK: Duration = Duration::from_millis(200);
    static ASKED: AtomicBool = AtomicBool::new(false);

    extern "C" {
        fn signal(number: i32, handler: extern "C" fn(i32)) -> usize;
    }

    /// A second SIGTERM changes nothing: fly.io has been reported to send two at once `[I]`.
    extern "C" fn asked(_: i32) {
        ASKED.store(true, Ordering::Relaxed);
    }

    pub fn finish_first(relay: l2_relay::Handle) {
        // SAFETY: `signal(2)`; the handler only stores to an atomic (`signal-safety(7)`).
        unsafe { signal(SIGTERM, asked) };
        std::thread::spawn(move || loop {
            std::thread::sleep(LOOK);
            if ASKED.load(Ordering::Relaxed) {
                relay.finish();
                if relay.finished() {
                    println!("stopped");
                    std::process::exit(0);
                }
            }
        });
    }
}
