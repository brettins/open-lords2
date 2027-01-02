//! #160: what a peer's command names, checked against its seat in `Game::apply`.
//! [D] netcode (`docs/netcode.md`): the original's packet readers apply each field
//! unchecked. A refusal is a no-op on every peer: the verdict reads only the world,
//! the seat table and the payload.

use super::*;
use crate::battlefield::BattleOp;
use l2_kingdom::divide::SplitInto;
use Claim::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    OwnCounty(usize),
    County(usize),
    OwnUnit(usize),
    /// A lord, 1..`MAX_REALMS`.
    Realm(u8),
    Tile((u8, u8)),
    /// An army, a county and a tile a split into a castle names.
    CastleSplit(usize, u8, (u8, u8)),
    NotNegative(i32),
    /// The seat that hosts: slot 0, where `Driver::host` seats it, or the one that took over. `[D]` C403.
    Host,
    /// A network game's screens never send it.
    Withheld,
    /// The pending question's `choice_for` is 1: `Battle_ChooseSettlement` (`0x004A6A30`)
    /// gives only that seat widgets.
    Chooser,
    /// The live battle's choice is 1: `FUN_0043BA29` and `FUN_0043BD67` test it.
    BattleChooser,
    /// `FUN_0043BE65` confirmed, or `Battle_CheckOutcome` (`0x00477DFC`)'s banner wait run out
    /// on the choosing seat (`00470000.c:3307`).
    BattleOver,
    /// `Battle_OrderSelection` (`0x0043C634`) passes the hovered enemy.
    EnemyFigure(usize),
    /// `FUN_0043C77A` (`0x0043C77A`) orders the seat's `DAT_0053E984`.
    OwnBattleUnit(usize),
    /// `FUN_0043BBE7` (`0x0043BBE7`): the sender holds army B and the castle is level 3 or more.
    Garrison,
}

/// [I] ours: a hostile seat cannot fill stderr.
const LOGGED: u32 = 32;

pub trait Claims {
    fn claims(&self) -> Vec<Claim>;
}

impl Game {
    fn admits(&self, claim: Claim) -> bool {
        let county = |c: usize| u8::try_from(c).ok().filter(|&c| self.is_county(c));
        match claim {
            OwnCounty(c) => county(c).is_some_and(|c| self.is_players(c)),
            County(c) => county(c).is_some(),
            OwnUnit(u) => self.is_players_unit(u),
            Realm(r) => (1..l2_kingdom::MAX_REALMS).contains(&usize::from(r)),
            Tile((x, y)) => usize::from(x.max(y)) < l2_kingdom::map::MAP_DIM,
            CastleSplit(army, c, tile) => self.offers_castle_split(army, c, tile),
            NotNegative(n) => n >= 0,
            Host => self.realm_of(self.net.host.unwrap_or(l2_net::PlayerSlot::new(0))) == Some(self.player),
            Withheld => false,
            Chooser => crate::turn::pending_question(self).is_none_or(|q| {
                self.chooses(q.choice_for(self, self.player), (q.attacker_owner, q.defender_owner))
            }),
            BattleChooser => battle_sides(self).is_none_or(|s| self.chooses(battle_choice(self, self.player), s)),
            BattleOver => self.battle.as_deref().is_none_or(|b| {
                b.autocalc || b.over() && battle_sides(self).is_none_or(|s| self.chooses(battle_choice(self, self.player), s))
            }),
            EnemyFigure(t) => self.battle.as_deref().is_none_or(|b| b.runner.is_enemy(self.player, t)),
            OwnBattleUnit(u) => self.battle.as_deref().is_none_or(|b| b.runner.owns_unit(self.player, u)),
            Garrison => self.battle.as_deref().is_none_or(|b| b.castle_level >= Some(3) && holds_garrison(self, self.player)),
        }
    }

    /// As `concerns`: single player, and a battle with no seated side, are unguarded.
    fn chooses(&self, choice: u8, (a, d): (u8, u8)) -> bool {
        !self.seated() || self.unseated(a, d) || choice == 1
    }

    /// The first claim the sender may not make; `player` is the sender.
    pub(super) fn refusal(&self, command: &GameCommand) -> Option<Claim> {
        command.claims().into_iter().find(|&c| !self.admits(c))
    }

    /// Outside the digest: `net` is the seat's. The first `LOGGED` are printed.
    pub(super) fn log_refusal(&mut self, slot: l2_net::PlayerSlot, command: &GameCommand, claim: Claim) {
        self.net.refused += 1;
        if self.net.refused <= LOGGED {
            let what: String = format!("{command:?}").chars().take(120).collect();
            eprintln!("network: {slot:?} (realm {}) sent {what}; refused, {claim:?} (#160)", self.player);
        }
    }
}

impl Game {
    /// [D] #160: `MoveOrder_ConfirmGarrison` (`0x004A9372`, `004a0000.c:3903-3913`) offers the
    /// split (0xA6) only for a castle tile of the mover's own county; `Army_SplitConfirm`
    /// (`0x00437AFB`) then checks the room alone, and `NetAct_SplitArmy` (`0x00447D72`)
    /// nothing. When it lands we refuse a castle besieged, under construction, ruined or full
    /// since; the original splits into it.
    fn offers_castle_split(&self, army: usize, county: u8, tile: (u8, u8)) -> bool {
        usize::from(tile.0.max(tile.1)) < l2_kingdom::map::MAP_DIM
            && super::castle_county(&self.kingdom.campaign.map, tile) == Some(county)
            && self.is_players(county)
            && !matches!(super::garrison_refusal(self, army, county), Some(0x121 | 0xA4 | 0xA5 | 0x11B))
    }
}

macro_rules! claims {
    ($($name:ident |$o:ident| $body:expr;)*) => {$(
        impl Claims for $name {
            fn claims(&self) -> Vec<Claim> {
                let $o = self;
                $body
            }
        }
    )*};
}

claims! {
    OrderCastle |o| vec![OwnCounty(o.county.into())];
    ValidateSiegeLink |o| vec![OwnUnit(o.unit)];
    // [D] #136: `NetCmd_ReadMerchantTrade` (`0x004438C3`) trades in the packet's county.
    // [D] the merchant is unclaimed: `Map_Click` (`0x0043CE1A`) opens the stall on one in the
    // player's county, but merchants walk every tick; its morale prices, 100 for every merchant.
    Trade |o| vec![OwnCounty(o.county)];
    PayForHelp |_o| vec![];
    FormAlliance |o| vec![Realm(o.offerer)];
    OrderEngine |o| vec![OwnUnit(o.unit)];
    LiftSiege |o| vec![OwnUnit(o.unit)];
    ProceedSiege |o| vec![OwnUnit(o.unit)];
    // `Sidebar_Button` (`0x0043AE30`) opens 0x18 and 0x17 only when `owner == g_localPlayer`.
    SendSupplies |o| vec![OwnCounty(o.from.into()), County(o.to.into())];
    // [D] C257: the room sets Advanced Farming; `options/page/handlers.rs` withholds it.
    // [D] #719: the other four are the host's: `Menu_AdvancedOptions` (`0x004344F2`) opens the page for the master alone.
    ToggleOption |o| if o.option == GameOption::AdvancedFarming { vec![Withheld] } else { vec![Host] };
    SetQuirk |_o| vec![];
    RankRealms |_o| vec![];
    SetTaxRate |o| vec![OwnCounty(o.county.into())];
    SetRation |o| vec![OwnCounty(o.county.into())];
    SetRationSplit |o| vec![OwnCounty(o.county.into())];
    // `Sidebar_Button` (`0x0043AE30`), as SendSupplies.
    RaiseArmy |o| vec![OwnCounty(o.county.into())];
    SplitArmy |o| match o.into {
        SplitInto::Field => vec![OwnUnit(o.army)],
        SplitInto::Castle { county, tile } => {
            vec![OwnUnit(o.army), County(county.into()), Tile(tile), CastleSplit(o.army, county, tile)]
        }
    };
    LeaveCastle |o| vec![OwnUnit(o.unit)];
    DisbandArmy |o| vec![OwnUnit(o.army)];
    // [D] C311: `+0x152` names the mover's own army; `Unit_EnterOccupiedTile`
    // (`0x004658C1`) merges only one owner's.
    MoveUnit |o| if o.merge == 0 {
        vec![OwnUnit(o.unit), Tile(o.dest)]
    } else {
        vec![OwnUnit(o.unit), Tile(o.dest), OwnUnit(o.merge)]
    };
    MoveLabour |o| vec![OwnCounty(o.county.into())];
    BalanceLabour |o| vec![OwnCounty(o.county.into())];
    BalanceAllLabour |o| vec![OwnCounty(o.county.into())];
    PaintField |o| vec![OwnCounty(o.county)];
    ToggleIndustry |o| vec![OwnCounty(o.county)];
    EndTurn |_o| vec![];
    AnswerBattle |_o| vec![Chooser];
    TakeTheField |_o| vec![];
    FinishBattle |_o| vec![BattleOver];
    DismissReport |_o| vec![];
    BattleOrder |o| match o.op {
        BattleOp::Order { target: Some(t), .. } => vec![EnemyFigure(t)],
        BattleOp::Formation { unit, .. } => vec![OwnBattleUnit(unit)],
        BattleOp::Sally => vec![Garrison],
        // `g_battleChoiceOwner == 1`: Battle_AutocalcButton 0x0043BD67, Battle_RetreatButton 0x0043BA29 [V].
        // Both also refuse a network skirmish's defender (`DAT_0057A0F0`, `DAT_0053EF5C`), and ours has no network skirmish.
        BattleOp::Autocalc | BattleOp::Retreat => vec![BattleChooser],
        _ => vec![],
    };
    SendLetter |o| vec![Realm(o.to), NotNegative(o.gold)];
    // [D] negative gold, which `Net_DiploPost` (`0x00448308`) passes to `Diplo_Post`. [I]
    PostLetter |o| vec![Realm(o.to), NotNegative(o.gold)];
    GiftReply |o| vec![Realm(o.from)];
    EndAllianceReply |o| vec![Realm(o.with)];
    SetWeaponType |o| vec![OwnCounty(o.county)];
    SetIndustryShare |o| vec![OwnCounty(o.county)];
    ToComputer |o| vec![Host, Realm(o.realm)];
    BeginMove |_o| vec![];
}
