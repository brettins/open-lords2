//! Connecting to a host by its address, off the loop.

use super::{DEFAULT_PORT, HOST};
use l2_net::TcpTransport;
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// The join's thread: resolve, connect, and say why not in the player's terms.
pub(in crate::net) fn connect(address: &str) -> Result<TcpTransport, String> {
    dial_address(address).map_err(|(why, _)| why)
}

/// The reason, and `false` when this computer has no network to ask with, which says nothing of the host.
pub(in crate::net) fn dial_address(address: &str) -> Result<TcpTransport, (String, bool)> {
    let bad = || format!("\"{address}\" is not an address. Type the host's, as 192.168.1.20:{DEFAULT_PORT}.");
    let to = address.to_socket_addrs().ok().and_then(|mut a| a.next()).ok_or_else(|| (bad(), true))?;
    let stream = TcpStream::connect_timeout(&to, CONNECT_TIMEOUT).map_err(|e| {
        (cannot_reach(to, &e), left_this_computer(e.kind()))
    })?;
    TcpTransport::adopt(stream, HOST).map_err(|e| (e.to_string(), true))
}

fn left_this_computer(kind: ErrorKind) -> bool {
    !matches!(kind, ErrorKind::NetworkUnreachable | ErrorKind::NetworkDown | ErrorKind::AddrNotAvailable)
}

fn cannot_reach(to: SocketAddr, e: &std::io::Error) -> String {
    match e.kind() {
        ErrorKind::TimedOut | ErrorKind::WouldBlock => format!(
            "No answer from {to} in {} seconds. Check the address, and that the host's firewall lets the game in.",
            CONNECT_TIMEOUT.as_secs()
        ),
        ErrorKind::ConnectionRefused => {
            format!("{to} refused the connection: no game is hosted there. Check the port.")
        }
        _ => format!("Could not reach {to}: {e}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `[D]` C403: no route is this computer's own trouble; a refusal or silence is the host's. Ablation: `left_this_computer`.
    #[test]
    fn a_computer_without_a_network_has_not_asked() {
        assert!([ErrorKind::ConnectionRefused, ErrorKind::TimedOut, ErrorKind::HostUnreachable].into_iter().all(left_this_computer));
        assert!(!left_this_computer(ErrorKind::NetworkUnreachable) && !left_this_computer(ErrorKind::NetworkDown));
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert!(dial_address(&format!("127.0.0.1:{port}")).is_err_and(|(_, asked)| asked));
    }
}
