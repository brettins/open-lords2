//! `l2-relay` (C254). One line per event on stdout; never a game byte.

use l2_relay::{Config, Relay, CONNECTIONS, SMALLEST_GAME};

const DEFAULT_LISTEN: &str = "0.0.0.0:4714";

fn usage() -> ! {
    eprintln!(
        "usage: l2-relay [--listen <addr:port>] [--connections <n>] [--proxy-protocol]\n\
         --listen          default {DEFAULT_LISTEN}\n\
         --connections     open at once, a thread each; default {CONNECTIONS}\n\
         --proxy-protocol  a proxy in front sends a PROXY v1 line (tools/relay/README.md)"
    );
    std::process::exit(2)
}

fn count(text: &str) -> usize {
    text.parse().ok().filter(|&n| n >= SMALLEST_GAME).unwrap_or_else(|| usage())
}

fn main() {
    let mut listen = DEFAULT_LISTEN.to_string();
    let mut config = Config::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--listen" => listen = args.next().unwrap_or_else(|| usage()),
            "--connections" => config.connections = count(&args.next().unwrap_or_else(|| usage())),
            "--proxy-protocol" => config.proxied = true,
            _ => usage(),
        }
    }
    let relay = match Relay::bind(&listen) {
        Ok(r) => r.with_config(config),
        Err(e) => {
            eprintln!("l2-relay: cannot listen on {listen}: {e}");
            std::process::exit(1)
        }
    };
    if let Err(e) = relay.serve() {
        eprintln!("l2-relay: {e}");
        std::process::exit(1)
    }
}
