//! C389: a joiner whose host falls silent while another joiner is the one missing.

use crate::kit::{self, Seat};
use crate::seats::assets;
use l2_game::game::Assets;
use l2_game::net::{QUIET, TIMEOUT};
use l2_net::HaltReason;

/// Pumps the seats named, the others frozen with their connections open.
fn only(seats: &mut [Seat], assets: &Assets, who: &[usize], passes: u32) {
    for _ in 0..passes {
        who.iter().for_each(|&i| seats[i].pump(assets));
    }
}

fn three(tag: &str, body: impl FnOnce(&Assets, Vec<Seat>) + Send + 'static) {
    let tag = tag.to_string();
    kit::big_stack(move || {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope(&tag);
        let (seats, _) = kit::game(&assets, 3);
        body(&assets, seats);
    });
}

/// John's own box names the host after [`QUIET`]. After [`TIMEOUT`] he hosts if he is next in line (C403),
/// else he looks for whoever is, and his game stops after another.
fn john_gives_up(seats: &mut [Seat], assets: &Assets) {
    let at = seats.len() - 1;
    only(seats, assets, &[at], QUIET + 50);
    let john = &seats[at];
    assert_eq!(john.live().session.halt_reason(), None, "stopped too soon");
    assert!(john.game.net.quiet.contains(&"Richard".to_string()), "named {:?}", john.game.net.quiet);
    only(seats, assets, &[at], TIMEOUT);
    assert!(seats[at].game.net.host_silent || seats[at].game.net.hosting, "he waits for ever");
    // The search dials on threads, which need real time.
    kit::until_only(&mut seats[at], assets, |s| s.game.net.hosting || s.game.net.halted.is_some());
    let john = &seats[at];
    if john.game.net.hosting {
        return;
    }
    assert_eq!(john.live().session.halt_reason(), Some(&HaltReason::Timeout), "he waits for ever");
    assert_eq!(john.game.net.halted.as_deref(), Some("The connection to Richard's game was lost."));
}

/// Ablations: the joiner's `hush >= TIMEOUT` halt; `host_quiet`'s `hush` half.
#[test]
fn a_joiner_missing_only_another_joiner_still_notices_a_silent_host() {
    three("hush1", |assets, mut seats| {
        only(&mut seats, assets, &[0, 2], 200);
        only(&mut seats, assets, &[2], 50);
        john_gives_up(&mut seats, assets);
    });
}

/// Ablation: the `quiet.push` under `waiting`.
#[test]
fn a_joiner_told_to_wait_for_another_still_notices_a_silent_host() {
    three("hush2", |assets, mut seats| {
        drop(seats.remove(1));
        kit::until(&mut seats, assets, "John waits", |s| !s[1].game.net.waiting.is_empty());
        only(&mut seats, assets, &[0, 1], 200);
        john_gives_up(&mut seats, assets);
    });
}

/// Ablation: the host's `Delay` every `BEAT`.
#[test]
fn a_host_that_is_only_waiting_keeps_its_other_joiners() {
    three("hush3", |assets, mut seats| {
        only(&mut seats, assets, &[0, 2], 2 * TIMEOUT + 200);
        let john = &seats[2];
        assert_eq!(john.live().session.halt_reason(), None);
        assert_eq!(john.game.net.waiting, ["Matilda"]);
        assert!(john.game.net.quiet.is_empty(), "the host is alive: {:?}", john.game.net.quiet);
    });
}
