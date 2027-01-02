//! C403: a game's code goes to the player who takes the game over.

mod kit;

use std::io::Write;
use std::net::TcpStream;
use std::time::{Duration, Instant};

use kit::{answer, key, relay, T};
use l2_relay::client::{self, Fault};
use l2_relay::protocol::Answer;
use l2_relay::Config;

fn join(at: &str, code: &str, ctl: &mut TcpStream) -> (TcpStream, TcpStream) {
    let (to, by) = (at.to_string(), code.to_string());
    let joining = std::thread::spawn(move || client::join(&to, &by, T, T));
    let Some(Answer::Join(token)) = answer(ctl) else { panic!("no joiner") };
    let host_side = client::accept(at, &token, T).expect("ACCEPT 1");
    (host_side, joining.join().unwrap().expect("paired"))
}

fn refusal<X>(r: Result<X, Fault>) -> String {
    match r {
        Err(Fault::Refused(why)) => why,
        Err(other) => panic!("{other:?}"),
        Ok(_) => panic!("not refused"),
    }
}

/// Red on ablation of `orphaned` in `retire_code` (the code dies with its host), of the key test in
/// `take_code`, of the `orphaned` refusal in `enlist` (the joiner waits ten seconds).
#[test]
fn a_joined_games_code_waits_for_the_player_who_takes_over() {
    let at = relay(Config::default());
    let (mut ctl, code) = client::host(&at, T).unwrap();
    let k = key(&mut ctl);
    let _pair = join(&at, &code, &mut ctl);
    drop(ctl);
    let gone = (0..500).any(|_| {
        std::thread::sleep(Duration::from_millis(5));
        matches!(client::join(&at, &code, T, T), Err(Fault::Refused(why)) if why == "host left")
    });
    assert!(gone, "the code was not kept");
    assert_eq!(refusal(client::take(&at, &code, "AAAAAAAAAAAAAAAA", T)), "unknown code");
    let (mut next, again) = client::take(&at, &code, &k, T).expect("TAKE 1");
    assert_eq!(again, code);
    assert_ne!(key(&mut next), k);
    join(&at, &code, &mut next);
}

/// Red on ablation of `ptr_eq` in `retire_code` (the old host's end takes the code with it), of
/// `shutdown` in `take_code`, of the new key.
#[test]
fn a_host_the_relay_still_holds_loses_the_code_for_good() {
    let at = relay(Config::default());
    let (mut ctl, code) = client::host(&at, T).unwrap();
    let k = key(&mut ctl);
    let (mut next, _) = client::take(&at, &code, &k, T).unwrap();
    key(&mut next);
    assert_eq!(answer(&mut ctl), None, "the old control connection closes");
    std::thread::sleep(Duration::from_millis(100));
    join(&at, &code, &mut next);
    assert_eq!(refusal(client::take(&at, &code, &k, T)), "unknown code", "the old key is spent");
}

/// Red on ablation of `joined` in `retire_code`, or of `retain` on `config.rejoin` in `issue_code`; `hosted` in
/// the count per address (an orphan keeps its host from hosting again).
#[test]
fn an_empty_lobby_leaves_no_code_and_an_orphan_does_not_count() {
    let at = relay(Config { codes_per_ip: 1, rejoin: Duration::from_millis(300), ..Config::default() });
    let (mut ctl, empty) = client::host(&at, T).unwrap();
    let k = key(&mut ctl);
    drop(ctl);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(refusal(client::take(&at, &empty, &k, T)), "unknown code");
    let (mut ctl, code) = client::host(&at, T).unwrap();
    let k = key(&mut ctl);
    let _pair = join(&at, &code, &mut ctl);
    drop(ctl);
    std::thread::sleep(Duration::from_millis(100));
    let (_other, _) = client::host(&at, T).expect("the orphan is not this address's game");
    std::thread::sleep(Duration::from_millis(400));
    drop(_other);
    std::thread::sleep(Duration::from_millis(100));
    let _sweep = client::host(&at, T).unwrap();
    assert_eq!(refusal(client::take(&at, &code, &k, T)), "unknown code", "kept past `rejoin`");
}

/// A player who was next in line and no longer is keeps a key that opens nothing. Red on ablation of
/// `host.key =` in `new_key`.
#[test]
fn a_host_changes_its_key() {
    let at = relay(Config::default());
    let (mut ctl, code) = client::host(&at, T).unwrap();
    let old = key(&mut ctl);
    writeln!(ctl, "KEY").unwrap();
    let new = key(&mut ctl);
    assert_eq!(refusal(client::take(&at, &code, &old, T)), "unknown code");
    client::take(&at, &code, &new, T).expect("TAKE 1");
}

/// A host that never reads fills its socket and holds its writer's lock; taking its code over must not
/// wait for that with every other player outside. Red on ablation of `end` (a shutdown behind the lock).
#[test]
fn a_host_that_never_reads_does_not_hold_up_the_others() {
    let at = relay(Config::default());
    let (mut ctl, code) = client::host(&at, T).unwrap();
    let k = key(&mut ctl);
    ctl.set_write_timeout(Some(Duration::from_millis(300))).unwrap();
    let pings = "PING\n".repeat(20_000);
    while ctl.write_all(pings.as_bytes()).is_ok() {}
    let (to, by) = (at.clone(), code.clone());
    let taking = std::thread::spawn(move || client::take(&to, &by, &k, T).map(|_| ()));
    std::thread::sleep(Duration::from_millis(100));
    let t0 = Instant::now();
    client::host(&at, T).expect("another game");
    assert!(t0.elapsed() < Duration::from_secs(1), "waited {:?}", t0.elapsed());
    taking.join().unwrap().expect("TAKE 1");
}
