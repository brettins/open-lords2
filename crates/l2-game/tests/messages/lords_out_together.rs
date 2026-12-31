//! #578: `AI_RunTurnStep` (`0x0049A581`) recounts one realm a call, and `FUN_004BB978` (`0x004BB978`)
//! withholds the calls under an open letter [V].

use super::*;
use l2_game::turn::realm_turn_ended;

fn four_lords_out() -> (Game, Assets, Machine) {
    let (mut g, a, m) = world();
    g.prefs.tip_screens = false;
    for realm in 2..=5 {
        dispossess(&mut g, realm, 1);
    }
    (g, a, m)
}

/// The lords `Screen_DrawMenuBar` (`0x00419C78`) still draws a shield for.
fn shields(g: &Game) -> Vec<usize> {
    (2..=5).filter(|&r| !realm_turn_ended(g, r)).collect()
}

/// Ablation: `for id in 1..=5 { step_zero(game, id) }` in `open_players_turn`; the first letter opens on no shields.
#[test]
fn one_shield_goes_with_each_letter() {
    let (mut g, a, mut m) = four_lords_out();
    for out in 2..=5usize {
        open_the_scroll(&mut m, &mut g, &a);
        let open = g.messages.open().map(|r| (r.group, r.from));
        assert_eq!(open, Some((194, out as u8)), "Foiled again, from lord {out}");
        let left: Vec<usize> = (out + 1..=5).collect();
        assert_eq!(shields(&g), left, "lord {out}'s letter is open");
        for _ in 0..20 {
            tick(&mut m, &mut g, &a);
        }
        assert_eq!(shields(&g), left, "and nobody is recounted under it");
        send(&mut m, &mut g, &a, Event::RightClick { x: 4, y: 4 });
    }
    open_the_scroll(&mut m, &mut g, &a);
    assert_eq!(g.messages.open().map(|r| r.group), Some(225), "Victory!");
}

/// [D] netcode, `tick_gate::withheld`: `FUN_004BB978` withholds them in a network game too, through
/// `DAT_004E3240[0x0E]`; one seat's letter cannot pause ours. Ablation: `multiplayer` dropped from `tick_gate::withheld`.
#[test]
fn a_network_game_recounts_them_all_under_the_first_letter() {
    let (mut g, a, mut m) = four_lords_out();
    g.multiplayer = true;
    open_the_scroll(&mut m, &mut g, &a);
    assert_eq!(shields(&g), vec![3, 4, 5]);
    for _ in 0..3 {
        tick(&mut m, &mut g, &a);
    }
    assert_eq!(m.top_id(), Some(ScreenId::Message), "the first letter is still open");
    assert_eq!(shields(&g), Vec::<usize>::new());
}
