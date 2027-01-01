//! C388: a realm, and the battle in hand, when a player's seat goes to the computer.

use super::*;
use crate::engagement;
use crate::game::Game;
use l2_sim::{SIDE_A, SIDE_B};

/// C240, C260: these realms are the computer's from here, `ai::steps` skips `is_human`. #29: nobody answers their offers.
pub(crate) fn hand_over(game: &mut Game, realms: &[u8]) {
    for &r in realms {
        if let Some(realm) = game.kingdom.realms.get_mut(r as usize) {
            realm.is_human = false;
        }
        l2_kingdom::diplomacy::forget_offers(&mut game.kingdom.realms, r);
        for (_, u) in game.kingdom.campaign.units.iter_mut().filter(|(_, u)| u.owner == r) {
            u.owner_is_human = false;
        }
    }
    // `saves::alone` runs at every load, mostly with nobody to hand over.
    if !realms.is_empty() {
        settle_unseated(game);
    }
}

/// `[D]` C388: a battle on the field, or asked and not yet begun, whoever fights it.
pub(crate) fn mid_battle(game: &Game) -> bool {
    game.battle.as_deref().is_some_and(|b| !b.skirmish) || pending_question(game).is_some()
}

/// `[D]` C388: whether the game stands still for `realm`'s player when they go; not for a fallen one.
pub(crate) fn battle_waits_for(game: &Game, realm: u8) -> bool {
    game.kingdom.realms[realm as usize].in_play && mid_battle(game)
}

/// Call after `Realm::is_human` changes with a battle fought or asked. The original hands no
/// battle over: `Net_OnSessionEvent` (`0x0043E6A2`) eliminates the realm. `[D]`
/// A question with no `ownerIsHuman` side is the autocalc's, `Battle_ChooseSettlement` (`0x004A6A30`) `[V]`.
/// So is a battle under way, `[D]` ours, its casualties written back first as a network game's Autocalc does,
/// `FUN_0043BDCD` (`0x0043BDCD`, `g_multiplayer != 0`) `[V]`, B76.
pub(crate) fn settle_unseated(game: &mut Game) {
    let step = if let Some(b) = game.battle.as_deref_mut().filter(|b| !b.skirmish) {
        // Not `battle_sides`: its fallback is this seat's own realm.
        let k = &mut game.kingdom;
        let human = |u: usize| k.campaign.units.get(u).is_some_and(|u| k.owner_is_human(u.owner));
        let (a, d) = (human(b.attacker), human(b.defender));
        b.runner.set_commander(SIDE_A, d);
        b.runner.set_commander(SIDE_B, a);
        if a || d {
            return;
        }
        b.autocalc = b.conclusion.is_none() && b.runner.conclusion().is_none();
        if b.autocalc {
            engagement::write_casualties(k, b.attacker, b.defender, &b.runner);
        }
        finish_battle(game)
    } else {
        let human = |r: u8| game.kingdom.owner_is_human(r);
        if !pending_question(game).is_some_and(|q| !human(q.attacker_owner) && !human(q.defender_owner)) {
            return;
        }
        let answer = game.field_policy;
        answer_battle(game, answer)
    };
    let _ = crate::command::hand_to_map(game, step);
}
