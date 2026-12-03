#![allow(unused_imports)]

mod pacing_tests;
mod frame_order;
mod game_speed;
pub use pacing_tests::*;

use super::*;

use l2_game::audio::{self, Audio};
use l2_game::game::Assets;
use l2_game::input::{Event, Key};
use l2_game::scenario;
use l2_game::screen::{Ctx, Machine, ScreenId};
use l2_kingdom::tables::Tables;
use l2_kingdom::UnitKind;

fn watch_a_turn(game: &mut l2_game::Game, machine: &mut Machine) -> Vec<Vec<(u8, u8)>> {
    let assets = Assets::placeholder();
    let slots = merchant_slots(game);
    let before = game.kingdom.turn_count;

    {
        let mut ctx = Ctx { game, assets: &assets };
        machine.handle(l2_game::screens::map::END_TURN_BUTTON.click(), &mut ctx);
    }
    assert!(l2_game::turn::turn_in_flight(game), "End Turn started a turn");

    let mut trail: Vec<Vec<(u8, u8)>> = vec![Vec::new(); slots.len()];
    for _ in 0..GIVE_UP {
        {
            let mut ctx = Ctx { game, assets: &assets };
            machine.update(&mut ctx);
        }
        assert_eq!(
            machine.top_id(),
            Some(ScreenId::Campaign),
            "nobody is at war on turn one, so nothing may come up over the map",
        );
        for (i, &slot) in slots.iter().enumerate() {
            let u = game.kingdom.campaign.units.get(slot).expect("a merchant is never lost");
            trail[i].push(u.tile());
        }
        if game.kingdom.turn_count > before {
            return trail;
        }
    }
    panic!("the turn never came round in {GIVE_UP} frames");
}

fn entries(path: &[(u8, u8)]) -> Vec<u32> {
    path.windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] != w[1])
        .map(|(i, _)| i as u32 + 1)
        .collect()
}


/// Turn 1 of a load walks on the stale g_moveCost (B108); Turn_Tick
/// 0x0049A010 phase 7 rebuilds it. Plays turn 1 and phases 1-3 of turn 2 up to the player's phase 4.
fn second_turn(game: &mut l2_game::Game, machine: &mut Machine) {
    let assets = Assets::placeholder();
    watch_a_turn(game, machine);
    for _ in 0..GIVE_UP {
        if game.kingdom.turn.phase == l2_kingdom::phase::Phase::PlayersTurn && !l2_game::turn::turn_in_flight(game) {
            return;
        }
        let mut ctx = Ctx { game, assets: &assets };
        machine.update(&mut ctx);
    }
    panic!("turn 2 never reached the player's phase 4");
}
