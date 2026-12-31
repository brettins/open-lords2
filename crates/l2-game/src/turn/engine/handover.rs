//! C388: the battle in hand when a realm's seat goes to the computer.

use super::*;
use crate::game::Game;
use l2_sim::{SIDE_A, SIDE_B};

/// Call after `Realm::is_human` changes with a battle fought or asked. The original has none:
/// `Net_OnSessionEvent` (`0x0043E6A2`) eliminates the realm. `[D]`
/// `Battle_ChooseSettlement` (`0x004A6A30`) is the rule kept: no `ownerIsHuman` side, no prompt
/// and no field, the autocalc settles it `[V]`.
pub(crate) fn settle_unseated(game: &mut Game) {
    let human = |r: u8| game.kingdom.realms.get(r as usize).is_some_and(|r| r.is_human);
    let sides = crate::command::battle_sides(game);
    if let Some((b, (a, d))) = game.battle.as_deref_mut().filter(|b| !b.skirmish).zip(sides) {
        let (a, d) = (human(a), human(d));
        b.runner.set_commander(SIDE_A, d);
        b.runner.set_commander(SIDE_B, a);
        if !a && !d {
            b.autocalc = b.conclusion.is_none();
            let _ = finish_battle(game);
        }
        return;
    }
    if pending_question(game).is_some_and(|q| !human(q.attacker_owner) && !human(q.defender_owner)) {
        let answer = game.field_policy;
        let _ = answer_battle(game, answer);
    }
}
