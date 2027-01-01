//! A battle click as a command: the runner changes on its tick, on every peer.
//! `docs/netcode.md` Â§4.

use super::codec::Wire;
use super::*;
use crate::battlefield::{BattleOp, LiveBattle, Verb};
use l2_net::{Canonical, CodecError, Reader};
use l2_sim::runner::Formation;

impl Wire for Vec<usize> {
    fn put(&self, out: &mut Canonical) {
        out.seq(self, |c, i| i.put(c));
    }
    fn get(input: &mut Reader<'_>) -> Result<Self, CodecError> {
        input.seq(|r| usize::get(r))
    }
}

impl Wire for Vec<u8> {
    fn put(&self, out: &mut Canonical) {
        out.seq(self, |c, b| c.u8(*b));
    }
    fn get(input: &mut Reader<'_>) -> Result<Self, CodecError> {
        input.seq(|r| r.u8())
    }
}

const FORMATIONS: [Formation; 3] = [Formation::Keep, Formation::Line, Formation::Column];

impl Wire for BattleOp {
    fn put(&self, out: &mut Canonical) {
        match self {
            BattleOp::Pick { lo, hi, commit } => {
                out.u8(0);
                lo.put(out);
                hi.put(out);
                commit.put(out);
            }
            BattleOp::Drop { figure } => {
                out.u8(1);
                figure.put(out);
            }
            BattleOp::Clear => out.u8(2),
            BattleOp::Recall { figures } => {
                out.u8(3);
                figures.put(out);
            }
            BattleOp::Order { cell, target, woodland } => {
                out.u8(4);
                cell.put(out);
                target.put(out);
                woodland.put(out);
            }
            BattleOp::Formation { unit, formation } => {
                out.u8(5);
                unit.put(out);
                out.u8(FORMATIONS.iter().position(|f| f == formation).unwrap_or(0) as u8);
            }
            BattleOp::Pause => out.u8(6),
            BattleOp::Charge => out.u8(7),
            BattleOp::Sally => out.u8(8),
            BattleOp::Autocalc => out.u8(9),
            BattleOp::SkipOutcome => out.u8(10),
            BattleOp::Retreat => out.u8(12),
            BattleOp::Command { men, verb, at, target, queue } => {
                out.u8(11);
                men.put(out);
                out.u8(verb.tag());
                at.put(out);
                target.put(out);
                queue.put(out);
            }
        }
    }

    fn get(input: &mut Reader<'_>) -> Result<Self, CodecError> {
        let at = input.position();
        let bad = |tag, what| CodecError::BadTag { tag, expected: what, at };
        Ok(match input.u8()? {
            0 => BattleOp::Pick {
                lo: Wire::get(input)?,
                hi: Wire::get(input)?,
                commit: Wire::get(input)?,
            },
            1 => BattleOp::Drop { figure: Wire::get(input)? },
            2 => BattleOp::Clear,
            3 => BattleOp::Recall { figures: Wire::get(input)? },
            4 => BattleOp::Order {
                cell: Wire::get(input)?,
                target: Wire::get(input)?,
                woodland: Wire::get(input)?,
            },
            5 => {
                let unit = Wire::get(input)?;
                let tag = input.u8()?;
                let formation = *FORMATIONS.get(tag as usize).ok_or(bad(tag, "formation"))?;
                BattleOp::Formation { unit, formation }
            }
            6 => BattleOp::Pause,
            7 => BattleOp::Charge,
            8 => BattleOp::Sally,
            9 => BattleOp::Autocalc,
            10 => BattleOp::SkipOutcome,
            11 => {
                let men = Wire::get(input)?;
                let tag = input.u8()?;
                let verb = Verb::from_tag(tag).ok_or(bad(tag, "verb"))?;
                BattleOp::Command {
                    men,
                    verb,
                    at: Wire::get(input)?,
                    target: Wire::get(input)?,
                    queue: Wire::get(input)?,
                }
            }
            12 => BattleOp::Retreat,
            tag => return Err(bad(tag, "battle order")),
        })
    }
}

/// The realms on the two sides of the live battle.
pub(crate) fn battle_sides(game: &Game) -> Option<(u8, u8)> {
    let b = game.battle.as_ref()?;
    let owner = |u: usize| game.kingdom.campaign.units.get(u).map_or(b.owner, |u| u.owner);
    Some((owner(b.attacker), owner(b.defender)))
}

/// `g_battleChoiceOwner` as `seat` sees the live battle; 0 with none.
pub(crate) fn battle_choice(game: &Game, seat: u8) -> u8 {
    match (game.battle.as_deref(), battle_sides(game)) {
        (Some(b), Some(sides)) => crate::turn::choice_view(game, b.choice_owner, sides, seat),
        _ => 0,
    }
}

/// `g_units[…].owner` of one side: `SIDE_B` is `g_battleArmyA`, `SIDE_A` `g_battleArmyB`.
pub(crate) fn side_owner(game: &Game, live: &LiveBattle, side: l2_sim::Side) -> Option<u8> {
    // FUN_0042BA40 0x0042BA40 00420000.c:4673-4691 gives both records an owner in a skirmish; ours has no unit there, and a
    // figure's owner is cleared with its corpse, so the ratings sheet answers. [V]
    if live.skirmish {
        return Some(game.battle_master.owner_of(side));
    }
    let unit = if side == l2_sim::SIDE_B { live.attacker } else { live.defender };
    game.kingdom.campaign.units.get(unit).map(|u| u.owner)
}

/// The screen's `garrison_is_local` for `realm`: it owns the live battle's army B.
pub(crate) fn holds_garrison(game: &Game, realm: u8) -> bool {
    game.battle.as_deref().is_some_and(|l| side_owner(game, l, l2_sim::SIDE_A) == Some(realm))
}

/// Seated, only a side's seat orders its men. `[I]` ours: the original has one seat.
impl Order for BattleOrder {
    type Reply = bool;
    fn run(self, game: &mut Game) -> bool {
        if !turn::concerns(game, battle_sides(game)) {
            return false;
        }
        let realm = game.player;
        let quirks = game.kingdom.options.quirks;
        // [D] C445, ours: a battle that has ended is not given up; over the network the order can land a tick after the end.
        if matches!(self.op, BattleOp::Autocalc | BattleOp::Retreat)
            && game.battle.as_deref().is_none_or(|b| b.conclusion.is_some())
        {
            return false;
        }
        // [D] C445, B381: until the opening pause ends, the same sum as before the battle.
        if self.op == BattleOp::Autocalc && quirks.is_fixed(l2_net::Quirk::GivingUpIgnoresTheBattle) {
            let Some(live) = game.battle.as_deref_mut() else { return false };
            if !live.skirmish && live.runner.tick > 0 && live.fight_out() {
                return true;
            }
        }
        // [D] C453, B381: FUN_0043BB68 and FUN_0043BAF9 end in Battle_GiveUp 0x0043BE65, whose sum clears `g_battleWithdrawal`.
        if self.op == BattleOp::Retreat && quirks.is_fixed(l2_net::Quirk::GivingUpIgnoresTheBattle) {
            let attacks = game.battle.as_deref().and_then(|b| side_owner(game, b, l2_sim::SIDE_B)) == Some(realm);
            let Some(live) = game.battle.as_deref_mut() else { return false };
            return live.give_up(if attacks { l2_sim::SIDE_B } else { l2_sim::SIDE_A });
        }
        // FUN_0043BDCD 0x0043BDCD: `if (g_multiplayer != 0) Battle_WriteBackCasualties()` at the yes,
        // before command 0x3F's Battle_GiveUp (`00430000.c:6899-6907`) [V]. Ours does it in single player too, with B76 or B381 fixed. C417, C445.
        let keeps = game.multiplayer
            || quirks.is_fixed(l2_net::Quirk::AutocalcRevivesTheDead)
            || quirks.is_fixed(l2_net::Quirk::GivingUpIgnoresTheBattle);
        if self.op == BattleOp::Autocalc && keeps {
            crate::turn::write_back(game);
        }
        game.battle.as_deref_mut().is_some_and(|b| b.apply(realm, self.op))
    }
}
