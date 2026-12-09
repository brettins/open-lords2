//! `[I]` #26: the input delay is each seat's own; changing it mid-game, up or down, on
//! one seat or several at different ticks, changes no seat's world.

use super::*;

const ROUNDS: usize = 160;

fn played(change: impl Fn(usize, usize) -> Option<u32>) -> (Table, usize) {
    let mut table = Table::new(Config::battle(), 3, 0x26);
    let issued = std::cell::Cell::new(0);
    for round in 0..ROUNDS {
        for i in 0..3 {
            if let Some(d) = change(round, i) {
                table.peers[i].session.set_input_delay(d);
            }
        }
        table.run_scheduled(1, |slot, at| {
            let order = (at.0 % 7 == slot as u32).then_some(Order::Attack { unit: slot as u32 });
            issued.set(issued.get() + order.is_some() as usize);
            order
        });
    }
    table.run(30);
    (table, issued.get())
}

/// #26's claim that a delay needs no agreed tick; `set_input_delay`'s ablation is below.
#[test]
fn a_delay_changed_mid_game_on_any_seat_keeps_every_world_alike() {
    let (table, issued) = played(|round, i| match (round, i) {
        (20, 0) => Some(9),
        (25, 1) => Some(6),
        (40, 2) => Some(12),
        (70, 0) => Some(2),
        (90, 1) => Some(3),
        (110, 2) => Some(2),
        _ => None,
    });
    for p in &table.peers {
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        let ticks: Vec<Tick> = (0..p.sealed.len() as u32).map(Tick).collect();
        assert_eq!(p.sealed, ticks, "each tick sealed once, in order");
        assert_eq!(p.hashes, table.peers[0].hashes, "every seat ran the same ticks alike");
    }
    assert!(table.all_agree());
    let ran = table.peers[0].session.replay().unwrap().commands.len();
    assert_eq!(ran, issued, "no order lost or doubled");
    assert!(issued > 30);
    assert!(table.peers[0].hashes.len() > ROUNDS / 2, "the game ran");
}

/// Ablation: `self.config.input_delay = delay` in `Session::set_input_delay`.
#[test]
fn the_next_order_lands_the_new_delay_ahead() {
    let mut table = Table::new(Config::battle(), 2, 1);
    table.run(10);
    let s = &mut table.peers[0].session;
    s.set_input_delay(7);
    assert_eq!(s.execution_tick(), s.tick().plus(7));
}
