//! The one command list every state-changing player action goes through.
//! `docs/netcode.md` §2, §5 step 1; the codec is D-10.

mod admit;
mod battle;
mod codec;
mod garrison;
mod orders;
mod run;
mod turn;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod seat_tests;
#[cfg(test)]
mod purity_tests;
#[cfg(test)]
mod trade_tests;
#[cfg(test)]
mod admit_tests;
#[cfg(test)]
mod admit_battle_tests;
#[cfg(test)]
mod amount_tests;
#[cfg(test)]
mod alliance_tests;
#[cfg(test)]
mod castle_split_tests;
#[cfg(test)]
mod b294_tests;

pub use admit::Claim;
pub use orders::*;
pub use run::Castled;
pub(crate) use battle::{battle_choice, battle_sides, holds_garrison, side_owner};
pub(crate) use garrison::{castle_county, garrison_refusal};
pub(crate) use turn::{concerns, hand_to_map, time_up};

use crate::game::Game;
use crate::screen::Ctx;
use l2_net::PlayerSlot;

pub trait Order: Clone + Into<GameCommand> {
    type Reply;
    fn run(self, game: &mut Game) -> Self::Reply;
}

macro_rules! commands {
    ($($tag:literal $name:ident),* $(,)?) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum GameCommand { $($name($name)),* }

        $(impl From<$name> for GameCommand {
            fn from(o: $name) -> Self { GameCommand::$name(o) }
        })*

        impl GameCommand {
            pub fn tag(&self) -> u8 {
                match self { $(GameCommand::$name(_) => $tag),* }
            }

            fn run(self, game: &mut Game) {
                match self { $(GameCommand::$name(o) => { let _ = o.run(game); }),* }
            }

            pub fn claims(&self) -> Vec<Claim> {
                match self { $(GameCommand::$name(o) => admit::Claims::claims(o)),* }
            }

            /// #160: the census test's list; a command without a row fails it.
            #[cfg(test)]
            pub(crate) const NAMES: &'static [&'static str] = &[$(stringify!($name)),*];

            fn decode_tagged(
                tag: u8,
                at: usize,
                input: &mut l2_net::Reader<'_>,
            ) -> Result<GameCommand, l2_net::CodecError> {
                use codec::Wire;
                match tag {
                    $($tag => Ok(GameCommand::$name($name::get(input)?)),)*
                    tag => Err(l2_net::CodecError::BadTag { tag, expected: "game command", at }),
                }
            }

            fn encode_body(&self, out: &mut l2_net::Canonical) {
                use codec::Wire;
                match self { $(GameCommand::$name(o) => o.put(out)),* }
            }
        }
    };
}

commands! {
    0 OrderCastle,
    // 1: CombineArmies, retired by C311.
    2 ValidateSiegeLink,
    3 Trade,
    4 PayForHelp,
    5 FormAlliance,
    6 OrderEngine,
    7 LiftSiege,
    8 SendSupplies,
    9 ToggleOption,
    10 SetQuirk,
    11 RankRealms,
    12 SetTaxRate,
    13 SetRation,
    14 SetRationSplit,
    15 RaiseArmy,
    16 SplitArmy,
    17 LeaveCastle,
    18 DisbandArmy,
    19 MoveUnit,
    20 MoveLabour,
    21 BalanceLabour,
    22 BalanceAllLabour,
    23 PaintField,
    24 ToggleIndustry,
    25 EndTurn,
    26 AnswerBattle,
    27 TakeTheField,
    28 FinishBattle,
    29 DismissReport,
    30 BattleOrder,
    31 SendLetter,
    32 PostLetter,
    33 GiftReply,
    34 EndAllianceReply,
    35 SetWeaponType,
    36 SetIndustryShare,
    37 ToComputer,
    38 BeginMove,
    39 ProceedSiege,
}

/// The slot this machine issues from. `[I]` one seat until the lobby's
/// `Start` assigns seats (row net-kingdom-lockstep).
pub fn local() -> PlayerSlot {
    PlayerSlot::new(0)
}

impl Game {
    /// The seat table from `lobby::Start`; single player seats slot 0 alone.
    pub fn realm_of(&self, slot: PlayerSlot) -> Option<u8> {
        if self.seats.is_empty() {
            return (slot == local()).then_some(self.player);
        }
        self.seats.iter().find(|(s, _)| *s == slot).map(|&(_, realm)| realm)
    }

    /// `g_localPlayer` while `apply` has `player` set to the issuer.
    pub fn local_realm(&self) -> u8 {
        self.net.me.and_then(|s| self.realm_of(s)).unwrap_or(self.player)
    }

    /// More than one person plays this world: an End Turn is one seat's.
    pub fn seated(&self) -> bool {
        self.seats.len() > 1
    }

    /// No seat plays either side.
    pub(crate) fn unseated(&self, a: u8, d: u8) -> bool {
        !self.has_seat(a) && !self.has_seat(d)
    }

    /// A seat plays `realm`.
    pub fn has_seat(&self, realm: u8) -> bool {
        self.seats.iter().any(|&(_, r)| r == realm)
    }

    /// Commands from an unseated slot are dropped; #160, one naming what its seat
    /// may not is refused (`admit.rs`).
    pub fn apply(&mut self, slot: PlayerSlot, command: &GameCommand) {
        let Some(realm) = self.realm_of(slot) else { return };
        l2_net::trace!("order", 0, "GameCommand", slot = format!("{slot:?}"), cmd = format!("{command:?}"));
        let me = std::mem::replace(&mut self.player, realm);
        match self.refusal(command) {
            None => {
                self.unsaved = true;
                command.clone().run(self)
            }
            Some(claim) => self.log_refusal(slot, command, claim),
        }
        self.player = me;
    }

    /// [`Game::issue`] with no reply, so a network game does not run the order on a copy first (C445).
    pub fn send<O: Order>(&mut self, order: O) {
        if self.net.lockstep {
            self.net.outbox.push(order.into());
        } else {
            self.issue(order);
        }
    }

    /// Single player applies at once; the reply is what the screen reads.
    /// In a network game the order waits for its tick (`docs/netcode.md` §4)
    /// and the screen reads what it would do now, run on a copy.
    pub fn issue<O: Order>(&mut self, order: O) -> O::Reply {
        if !self.net.lockstep {
            l2_net::trace!("order", 0, "GameCommand", slot = -1, cmd = format!("{:?}", Into::<GameCommand>::into(order.clone())));
            self.unsaved = true;
            return order.run(self);
        }
        self.net.outbox.push(order.clone().into());
        let mut scratch = self.clone();
        scratch.net.lockstep = false;
        order.run(&mut scratch)
    }
}

impl Ctx<'_> {
    pub fn issue<O: Order>(&mut self, order: O) -> O::Reply {
        self.game.issue(order)
    }
}
