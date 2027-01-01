//! What a battle click changes in the runner, as data. Alone it applies at
//! once; in a network game it waits for its tick. `docs/netcode.md` §4.

use super::*;
pub use l2_sim::Verb;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BattleOp {
    Pick { lo: (u8, u8), hi: (u8, u8), commit: bool },
    Drop { figure: usize },
    Clear,
    Recall { figures: Vec<usize> },
    Order { cell: (u8, u8), target: Option<usize>, woodland: bool },
    Formation { unit: usize, formation: Formation },
    Pause,
    Charge,
    Sally,
    Autocalc,
    /// Retreat and Surrender: the original's command `0x3E`, `Battle_GiveUp` alone (`FUN_0043BB68`,
    /// `FUN_0043BAF9`) [V]. C417.
    Retreat,
    SkipOutcome,
    /// C272: every Modern order. `men` are fighter indices; the sim refuses the whole op when one
    /// is another seat's. `at` is the clicked cell, `target` an enemy figure.
    Command { men: Vec<u8>, verb: Verb, at: (u8, u8), target: Option<usize>, queue: bool },
}

/// What a seat does when its own queued op lands, read from the applied
/// result: a troop cry (`Sound_PlayTroopCry` `0x00499CB1`; `if_held`: only
/// with men picked; an order's names the men picked before it) or `FUN_0043C910`'s camera jump. `[I]` ours,
/// `docs/netcode.md` §4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Follow {
    Cry { class: u8, if_held: bool },
    Look,
}

impl LiveBattle {
    /// [`LiveBattle::act`]; queued, `follow` waits for the op to land.
    pub(crate) fn act_then(&mut self, op: BattleOp, follow: Follow) -> bool {
        if self.deferred {
            self.awaiting.push_back((op.clone(), follow));
        }
        self.act(op)
    }

    /// `troop` is the cry's before the op: `Battle_OrderSelection` (`0x0043C634`) cries, then orders, and an
    /// order can leave the bows out of the selection (C375). `[V]`
    fn landed(&mut self, op: &BattleOp, troop: u8) {
        let Some(i) = self.awaiting.iter().position(|(o, _)| o == op) else { return };
        let (_, follow) = self.awaiting.drain(..=i).last().expect("found");
        match follow {
            Follow::Cry { class, if_held } => {
                if matches!(op, BattleOp::Order { .. }) {
                    self.cries.push(Cry { troop, class });
                } else if !if_held || self.picked_count() != 0 {
                    self.cry(class);
                }
            }
            Follow::Look => self.look_at_selection(),
        }
    }

    /// `true` when it applied, or was queued.
    pub(crate) fn act(&mut self, op: BattleOp) -> bool {
        if self.deferred {
            self.outbox.push(op);
            return true;
        }
        let me = self.owner;
        self.apply(me, op)
    }

    /// `realm` is the issuing seat's; a figure or unit of another realm is refused.
    pub fn apply(&mut self, realm: u8, op: BattleOp) -> bool {
        let owns = |r: &BattleRunner, f: usize| {
            r.fighters.get(f).is_some_and(|f| r.sim.figures[f.sim].owner == realm)
        };
        let landed = (realm == self.owner && !self.awaiting.is_empty()).then(|| (op.clone(), self.cry_troop()));
        let regroup = match op {
            BattleOp::Pick { lo, hi, commit } => {
                self.runner.pick_box(realm, lo, hi, commit);
                commit
            }
            BattleOp::Drop { figure } => {
                if !owns(&self.runner, figure) {
                    return false;
                }
                self.runner.deselect_figure(figure);
                true
            }
            BattleOp::Clear => {
                self.runner.clear_selection(realm);
                if realm == self.owner {
                    self.current_unit = 0;
                }
                false
            }
            BattleOp::Recall { figures } => {
                self.runner.clear_selection(realm);
                // `select_figure` refuses another realm's man.
                for f in figures {
                    self.runner.select_figure(f, realm);
                }
                true
            }
            BattleOp::Order { cell, target, woodland } => {
                // `Battle_OrderClicked` and `BattleMap_Click` test `DAT_0053F238`.
                if self.paused || !self.runner.order_selected(realm, cell.0, cell.1, target, woodland) {
                    return false;
                }
                true
            }
            BattleOp::Formation { unit, formation } => {
                if unit == 0 {
                    return false;
                }
                self.runner.order_formation(unit, formation);
                false
            }
            BattleOp::Pause => {
                if self.choice_owner == 0 {
                    return false;
                }
                self.paused = !self.paused;
                false
            }
            BattleOp::Charge => {
                // Battle_ChargeButton 0x0043BD02 00430000.c:6857 `if ((g_battleChoiceOwner != 0) && (DAT_0055322c == 0))`
                if self.choice_owner == 0 || self.has_charged(realm) {
                    return false;
                }
                self.charged |= 1 << realm;
                self.runner.charge_all(realm);
                false
            }
            BattleOp::Sally => {
                if self.sallied || !self.runner.lower_drawbridge() {
                    return false;
                }
                self.sallied = true;
                false
            }
            BattleOp::Autocalc | BattleOp::Retreat => {
                self.autocalc = true;
                false
            }
            BattleOp::Command { men, verb, at, target, queue } => {
                // No pause test: Tier 1 row 6, orders while paused, is the point of the scheme.
                if self.runner.command(realm, &men, verb, at, target, queue).is_none() {
                    return false;
                }
                false
            }
            BattleOp::SkipOutcome => {
                if self.mode != Mode::Outcome {
                    return false;
                }
                self.outcome_ticks = OUTCOME_FRAMES + 1;
                false
            }
        };
        if regroup {
            let unit = self.runner.regroup_selection(realm);
            if realm == self.owner {
                self.current_unit = unit;
            }
        }
        if let Some((op, troop)) = landed {
            self.landed(&op, troop);
        }
        self.redraw = true;
        true
    }
}
