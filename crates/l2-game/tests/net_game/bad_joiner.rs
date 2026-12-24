//! #172: a seated joiner's refused tick costs that joiner its seat, and its own halt is a lost connection; neither ends the game for everyone.
//! Real TCP on 127.0.0.1.

use crate::kit::{self, Seat};
use crate::seats::assets;
use l2_net::HaltReason;

fn after(seats: &mut [Seat], assets: &l2_game::game::Assets) {
    let at = seats[0].tick();
    kit::until(seats, assets, "the host runs on", |s| s[0].tick() > at + 300);
    let host = &seats[0];
    assert!(host.game.net.halted.is_none(), "{:?}", host.game.net.halted);
    assert!(!host.game.kingdom.realms[2].is_human, "the computer plays the removed realm");
    assert_eq!(host.game.seats.len(), 1);
}

/// Ablations: the `remove_seat` call on a refused tick in `Live::from_joiner` back to `session.halt`; the `NoSeat` send in `remove_seat`; `told` in `Live::report`.
#[test]
fn a_tick_the_host_refuses_costs_that_joiner_its_seat() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("badtick");
        let (mut seats, _) = kit::game(&assets, 2);
        seats[1].live.as_mut().unwrap().session.set_input_delay(5_000);
        after(&mut seats, &assets);
        let told = seats[1].game.net.halted.as_deref();
        assert_eq!(told, Some(l2_game::net::words::no_seat(l2_net::NoSeat::Retired).as_str()), "the removed seat is told why");
    });
}

/// The host waits for the seat as for a lost connection and may hand it to the computer.
/// Ablation: the `Halt` arm in `Live::from_joiner` back to `session.halt`.
#[test]
fn a_joiners_own_halt_is_a_lost_connection_the_host_waits_on() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("badhalt");
        let (mut seats, _) = kit::game(&assets, 2);
        seats[1].live.as_mut().unwrap().session.halt(HaltReason::Protocol { detail: "I quit".into() });
        kit::until(&mut seats, &assets, "the host waits", |s| !s[0].game.net.waiting.is_empty());
        assert!(seats[0].game.net.halted.is_none(), "{:?}", seats[0].game.net.halted);
        seats[0].game.net.computer_plays = true;
        after(&mut seats, &assets);
    });
}

/// Three seats: the third is removed and the other two play on in step.
/// Ablation: the `remove_seat` call on a refused tick in `Live::from_joiner`.
#[test]
fn the_other_seats_play_on_in_step_when_one_is_removed() {
    kit::big_stack(|| {
        let Some(assets) = assets() else { l2_testkit::skip!("no install") };
        let _scope = kit::scope("badtick3");
        let (mut seats, _) = kit::game(&assets, 3);
        seats[2].live.as_mut().unwrap().session.set_input_delay(5_000);
        let at = seats[0].tick();
        let rest = |s: &[Seat]| s[..2].iter().all(|x| x.tick() > at + 300);
        kit::until(&mut seats, &assets, "both run on", rest);
        for s in &seats[..2] {
            assert!(s.game.net.halted.is_none() && s.game.net.waiting.is_empty(), "{:?}", s.game.net.halted);
            assert!(!s.game.kingdom.realms[seats[2].game.player as usize].is_human, "the computer plays the removed realm");
        }
        let t = kit::common_tick(&seats[..2]);
        assert_eq!(seats[0].hash_at(t), seats[1].hash_at(t), "the seats agree at {t:?}");
    });
}

/// Every resync and rejoin goes to every joiner. Ablation: `encode_anonymous` in `resync::encode`.
#[test]
fn a_resync_carries_no_install_id() {
    let mut game = l2_game::game::Game::new(1);
    game.owners = vec![(1, kit::install(1)), (2, kit::install(2))];
    let bytes = l2_game::net::resync::encode(&game, 0);
    let save = l2_net::Reader::new(&bytes).bytes().expect("the save").to_vec();
    let sent = l2_game::save::decode(&save, l2_kingdom::tables::Tables::DEFAULT).expect("a save");
    assert!(sent.owners.is_empty());
}
