//! #728: a realm given to the computer has a lord to play it.

use super::*;

fn world() -> Game {
    let mut g = Game::new(1);
    for (r, lord, shield) in [(1, 0, 1), (2, 0, 2), (3, 2, 3), (4, 0, 5)] {
        let realm = &mut g.kingdom.realms[r];
        (realm.in_play, realm.is_human, realm.lord, realm.shield_index) = (true, lord == 0, lord, shield);
        g.player_names[r] = crate::text::PlayerName::new("Somebody");
    }
    g
}

/// Ablations: `seat_lords` in `hand_over`; `taken` in `free_lord`; `o.in_play`; the name's `EMPTY`.
#[test]
fn a_realm_handed_over_gets_a_lord_who_is_not_in_the_game() {
    let mut g = world();
    (g.kingdom.realms[5].in_play, g.kingdom.realms[5].lord) = (false, 3);
    hand_over(&mut g, &[1]);
    // Red: the Baron (2), who plays realm 3, then the Knight.
    assert_eq!(g.kingdom.realms[1].lord, 1);
    assert!(g.player_names[1].as_str().is_empty(), "the lord goes by the player's name");
    hand_over(&mut g, &[4]);
    assert_eq!(g.kingdom.realms[4].lord, 3, "blue is the Countess's");
    assert_eq!((g.kingdom.realms[2].lord, g.player_names[2].as_str().as_str()), (0, "Somebody"), "a person's realm is theirs");
}

/// Ablations: the `LORD_HUMAN` test in `seat_lords`; its `in_play`.
#[test]
fn a_lord_keeps_the_realm_and_a_fallen_realm_gets_none() {
    let mut g = world();
    g.kingdom.realms[2].in_play = false;
    hand_over(&mut g, &[2, 3]);
    assert_eq!((g.kingdom.realms[2].lord, g.kingdom.realms[3].lord), (0, 2));
}
