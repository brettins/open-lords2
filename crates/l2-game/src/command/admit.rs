//! #160: what a peer's command names, checked against its seat in `Game::apply`.
//! [D] netcode (`docs/netcode.md`): the original's packet readers apply each field
//! unchecked. A refusal is a no-op on every peer: the verdict reads only the world,
//! the seat table and the payload.

use super::*;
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
    NotNegative(i32),
    /// The host is slot 0: `Driver::host` seats it there. [I]
    Host,
    /// A network game's screens never send it.
    Withheld,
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
            NotNegative(n) => n >= 0,
            Host => self.realm_of(l2_net::PlayerSlot::new(0)) == Some(self.player),
            Withheld => false,
        }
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
    // `Sidebar_Button` (`0x0043AE30`) opens 0x18 and 0x17 only when `owner == g_localPlayer`.
    SendSupplies |o| vec![OwnCounty(o.from.into()), County(o.to.into())];
    // [D] C257: the room sets Advanced Farming; `options/page/handlers.rs` withholds it.
    ToggleOption |o| if o.option == GameOption::AdvancedFarming { vec![Withheld] } else { vec![] };
    SetQuirk |_o| vec![];
    RankRealms |_o| vec![];
    SetTaxRate |o| vec![OwnCounty(o.county.into())];
    SetRation |o| vec![OwnCounty(o.county.into())];
    SetRationSplit |o| vec![OwnCounty(o.county.into())];
    // `Sidebar_Button` (`0x0043AE30`), as SendSupplies.
    RaiseArmy |o| vec![OwnCounty(o.county.into())];
    SplitArmy |o| match o.into {
        SplitInto::Field => vec![OwnUnit(o.army)],
        SplitInto::Castle { county, tile } => vec![OwnUnit(o.army), County(county.into()), Tile(tile)],
    };
    LeaveCastle |o| vec![OwnUnit(o.unit)];
    DisbandArmy |o| vec![OwnUnit(o.army)];
    // [D] CNEW-garrison-lifecycle: `+0x152` names the mover's own army; `Unit_EnterOccupiedTile`
    // (`0x004658C1`) merges only one owner's.
    MoveUnit |o| {
        let mut c = vec![OwnUnit(o.unit), Tile(o.dest)];
        if o.merge != 0 {
            c.push(OwnUnit(o.merge));
        }
        c
    };
    MoveLabour |o| vec![OwnCounty(o.county.into())];
    BalanceLabour |o| vec![OwnCounty(o.county.into())];
    BalanceAllLabour |o| vec![OwnCounty(o.county.into())];
    PaintField |o| vec![OwnCounty(o.county)];
    ToggleIndustry |o| vec![OwnCounty(o.county)];
    EndTurn |_o| vec![];
    AnswerBattle |_o| vec![];
    TakeTheField |_o| vec![];
    FinishBattle |_o| vec![];
    DismissReport |_o| vec![];
    BattleOrder |_o| vec![];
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
