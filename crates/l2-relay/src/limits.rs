//! How much of the relay one address may hold (#14): open connections and
//! new ones a second, counted per [`source`].

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::protocol::MAX_WAITING;
use crate::server::Config;

/// Live codes one address may hold (#14).
pub const CODES_PER_IP: usize = 4;
/// [`CODES_PER_IP`] full games behind one router: a control connection, and a
/// JOIN and an ACCEPT for each of the 4 joiners (C254) (#14).
pub const CONNECTIONS_PER_IP: usize = CODES_PER_IP * (1 + 2 * MAX_WAITING);
/// The smallest game: the host's control connection, a JOIN and an ACCEPT (C254).
pub const SMALLEST_GAME: usize = 3;
/// One thread each. Linux gives a user `MemTotal / 128 KiB / 2` threads (`fork.c`
/// `set_max_threads`), about 900 on the 256 MB machine `[I]`, not measured there (#14).
pub const CONNECTIONS: usize = 768;

const SWEEP: Duration = Duration::from_secs(60);

/// The holder an address counts as: a v4-mapped v6 is its v4 (`[::]` listens
/// dual-stack), any other v6 its /48: counted by /64, one customer
/// holding a /48 could fill the relay (#14).
pub(crate) fn source(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from_bits(v6.to_bits() & (!0 << 80))),
        v4 => v4,
    }
}

struct Holder {
    open: usize,
    /// When the burst is whole again (#14).
    rested: Instant,
}

#[derive(Default)]
struct Table {
    open: usize,
    holders: HashMap<IpAddr, Holder>,
    swept: Option<Instant>,
}

#[derive(Default)]
pub(crate) struct Gate(Mutex<Table>);

impl Gate {
    fn table(&self) -> MutexGuard<'_, Table> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A place among `config.connections`, taken before a thread is spawned (#14).
    pub fn enter(self: &Arc<Gate>, config: &Config) -> Option<Pass> {
        let mut table = self.table();
        if table.open >= config.connections {
            return None;
        }
        table.open += 1;
        Some(Pass { gate: self.clone(), source: None })
    }

    #[cfg(test)]
    fn sizes(&self) -> (usize, usize) {
        let table = self.table();
        (table.open, table.holders.len())
    }
}

/// One open connection's place; dropping it gives the place back (#14).
pub(crate) struct Pass {
    gate: Arc<Gate>,
    source: Option<IpAddr>,
}

impl Pass {
    pub fn open(&self) -> usize {
        self.gate.table().open
    }

    /// False past `config.connections_per_ip` open, or past a burst of as many
    /// new ones refilled one per `config.refill` (#14).
    pub fn admit(&mut self, source: IpAddr, config: &Config, now: Instant) -> bool {
        let mut table = self.gate.table();
        if table.swept.is_none_or(|t| now.saturating_duration_since(t) >= SWEEP) {
            table.holders.retain(|_, h| h.open > 0 || h.rested > now);
            table.swept = Some(now);
        }
        let holder = table.holders.entry(source).or_insert(Holder { open: 0, rested: now });
        let rested = holder.rested.max(now) + config.refill;
        let burst = config.refill * config.connections_per_ip as u32;
        if holder.open >= config.connections_per_ip || rested - now > burst {
            return false;
        }
        holder.open += 1;
        holder.rested = rested;
        self.source = Some(source);
        true
    }
}

impl Drop for Pass {
    fn drop(&mut self) {
        let mut table = self.gate.table();
        table.open -= 1;
        if let Some(holder) = self.source.and_then(|s| table.holders.get_mut(&s)) {
            holder.open -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    /// Red on ablation of `to_canonical` or the /48 mask in `source`.
    #[test]
    fn a_v6_counts_as_its_network_and_a_mapped_v4_as_itself() {
        assert_eq!(source(ip("::ffff:192.0.2.7")), ip("192.0.2.7"));
        assert_ne!(source(ip("192.0.2.7")), source(ip("192.0.2.8")));
        assert_eq!(source(ip("2001:db8:1:2:aaaa::1")), source(ip("2001:db8:1:ffff::9")));
        assert_ne!(source(ip("2001:db8:1::1")), source(ip("2001:db8:2::1")));
    }

    /// Red on ablation of `rested - now > burst` in `admit`, or of `.max(now)`.
    #[test]
    fn a_burst_is_spent_and_refills_one_at_a_time() {
        let gate = Arc::new(Gate::default());
        let config = Config { connections_per_ip: 3, refill: Duration::from_secs(1), ..Config::default() };
        let (a, b, t0) = (ip("192.0.2.7"), ip("192.0.2.8"), Instant::now());
        let knock = |who, at| gate.enter(&config).unwrap().admit(who, &config, at);
        assert!((0..3).all(|_| knock(a, t0)));
        assert!(!knock(a, t0), "a fourth at once");
        assert!(knock(b, t0), "another address is not held to it");
        let t1 = t0 + Duration::from_secs(1);
        assert!(knock(a, t1) && !knock(a, t1), "one second buys one");
        let later = t0 + SWEEP / 2;
        assert!((0..3).all(|_| knock(a, later)) && !knock(a, later), "half a minute buys no more than the burst");
    }

    /// Red on ablation of either `-=` in `Pass::drop`; the `retain` in `admit`.
    #[test]
    fn a_closed_connection_gives_its_place_back_and_its_address_is_forgotten() {
        let gate = Arc::new(Gate::default());
        let config = Config { connections: 2, connections_per_ip: 1, refill: Duration::ZERO, ..Config::default() };
        let (a, t0) = (ip("192.0.2.7"), Instant::now());
        let mut first = gate.enter(&config).unwrap();
        assert!(first.admit(a, &config, t0));
        let mut second = gate.enter(&config).unwrap();
        assert!(!second.admit(a, &config, t0), "one open already");
        assert!(gate.enter(&config).is_none(), "both places taken");
        drop(first);
        assert!(second.admit(a, &config, t0));
        drop(second);
        assert_eq!(gate.sizes(), (0, 1));
        assert!(gate.enter(&config).unwrap().admit(ip("192.0.2.8"), &config, t0 + SWEEP));
        assert_eq!(gate.sizes(), (0, 1), "the idle address was swept");
    }
}
