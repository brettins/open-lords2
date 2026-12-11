//! #160: `FormAlliance` takes up only an alliance its sender was offered.

use super::*;
use crate::net::digest;

fn two_seats() -> Game {
    let mut game = Game::new(5);
    game.seats = vec![(PlayerSlot::new(0), 1), (PlayerSlot::new(1), 2)];
    game
}

/// Ablation: `accept_alliance`'s offer test, or `offer_alliance` in `SendLetter`'s run.
#[test]
fn a_seat_allies_only_with_a_realm_that_offered() {
    let mut g = two_seats();
    let before = digest(&g);
    g.apply(PlayerSlot::new(1), &FormAlliance { offerer: 1 }.into());
    assert_eq!(digest(&g), before, "no offer, no alliance");
    let offer = SendLetter { to: 2, kind: 3, gold: 0, county: 0, text: String::new() };
    g.apply(PlayerSlot::new(0), &offer.into());
    g.apply(PlayerSlot::new(1), &FormAlliance { offerer: 1 }.into());
    assert_eq!((g.kingdom.realms[1].ally, g.kingdom.realms[2].ally), (2, 1), "the letter's offer");
}
