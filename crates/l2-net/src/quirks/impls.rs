use super::*;


impl Quirk {
    pub const ALL: &'static [Quirk] = &[
        Quirk::HarvestIgnoresLabourCap,
        Quirk::EventDeckParityLocksOutEvenCounties,
        Quirk::FoundWeaponFollowsCountyId,
        Quirk::EmpireTaxHappinessWraps,
        Quirk::AnyAleFillsATinyVillage,
        Quirk::InflowListHasNoBreak,
        Quirk::ExtinctCountyRecordsNegativeDeaths,
        Quirk::AiUnrestDeadBand,
        Quirk::MercenaryBandOvershoots,
        Quirk::EmptyGameIsWonBySlotZero,
        Quirk::DeadHumanCanStillWin,
        Quirk::MutualDestructionIsAWin,
        Quirk::DeadArcherKeepsShooting,
        Quirk::SplitShortfallGoesUneaten,
        Quirk::FullHealthBandsGood,
        Quirk::UpgradeForgivesUnpaidCastle,
        Quirk::UnsownFieldLooksSown,
        Quirk::LostFieldCutsCropAgain,
        Quirk::MergeFreesMercenaryBand,
        Quirk::MopUpSoldierStopsAfterKill,
        Quirk::MopUpIgnoresOrders,
        Quirk::AiRallyOutlivesBattle,
        Quirk::BoxWrapsPastLastColumn,
        Quirk::BesiegedCastleTakesArmies,
        Quirk::SeasonSortieIsNeverAsked,
        Quirk::EnginesCannotBeReached,
        Quirk::SplitGarrisonIsNotCounted,
        Quirk::WagesWaitToBeCounted,
    ];

    pub const fn bit(self) -> u32 {
        self as u32
    }

    pub const fn entry(self) -> &'static str {
        match self {
            Quirk::HarvestIgnoresLabourCap => "B1",
            Quirk::EventDeckParityLocksOutEvenCounties => "B2",
            Quirk::FoundWeaponFollowsCountyId => "B3",
            Quirk::EmpireTaxHappinessWraps => "B4",
            Quirk::AnyAleFillsATinyVillage => "B10",
            Quirk::InflowListHasNoBreak => "B15",
            Quirk::ExtinctCountyRecordsNegativeDeaths => "B16",
            Quirk::AiUnrestDeadBand => "B17",
            Quirk::MercenaryBandOvershoots => "B42",
            Quirk::EmptyGameIsWonBySlotZero => "B51",
            Quirk::DeadHumanCanStillWin => "B52",
            Quirk::MutualDestructionIsAWin => "B53",
            Quirk::DeadArcherKeepsShooting => "B267",
            Quirk::SplitShortfallGoesUneaten => "B109",
            Quirk::FullHealthBandsGood => "B274",
            Quirk::UpgradeForgivesUnpaidCastle => "B279",
            Quirk::UnsownFieldLooksSown => "B294",
            Quirk::LostFieldCutsCropAgain => "B275",
            Quirk::MergeFreesMercenaryBand => "B309",
            Quirk::MopUpSoldierStopsAfterKill => "B277",
            Quirk::MopUpIgnoresOrders => "B278",
            Quirk::AiRallyOutlivesBattle => "B295",
            Quirk::BoxWrapsPastLastColumn => "B322",
            Quirk::BesiegedCastleTakesArmies => "B276",
            Quirk::SeasonSortieIsNeverAsked => "B325",
            Quirk::EnginesCannotBeReached => "B340",
            Quirk::SplitGarrisonIsNotCounted => "B341",
            Quirk::WagesWaitToBeCounted => "B342",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Quirk::HarvestIgnoresLabourCap => "HarvestIgnoresLabourCap",
            Quirk::EventDeckParityLocksOutEvenCounties => {
                "EventDeckParityLocksOutEvenCounties"
            }
            Quirk::FoundWeaponFollowsCountyId => "FoundWeaponFollowsCountyId",
            Quirk::EmpireTaxHappinessWraps => "EmpireTaxHappinessWraps",
            Quirk::AnyAleFillsATinyVillage => "AnyAleFillsATinyVillage",
            Quirk::InflowListHasNoBreak => "InflowListHasNoBreak",
            Quirk::ExtinctCountyRecordsNegativeDeaths => {
                "ExtinctCountyRecordsNegativeDeaths"
            }
            Quirk::AiUnrestDeadBand => "AiUnrestDeadBand",
            Quirk::MercenaryBandOvershoots => "MercenaryBandOvershoots",
            Quirk::EmptyGameIsWonBySlotZero => "EmptyGameIsWonBySlotZero",
            Quirk::DeadHumanCanStillWin => "DeadHumanCanStillWin",
            Quirk::MutualDestructionIsAWin => "MutualDestructionIsAWin",
            Quirk::DeadArcherKeepsShooting => "DeadArcherKeepsShooting",
            Quirk::SplitShortfallGoesUneaten => "SplitShortfallGoesUneaten",
            Quirk::FullHealthBandsGood => "FullHealthBandsGood",
            Quirk::UpgradeForgivesUnpaidCastle => "UpgradeForgivesUnpaidCastle",
            Quirk::UnsownFieldLooksSown => "UnsownFieldLooksSown",
            Quirk::LostFieldCutsCropAgain => "LostFieldCutsCropAgain",
            Quirk::MergeFreesMercenaryBand => "MergeFreesMercenaryBand",
            Quirk::MopUpSoldierStopsAfterKill => "MopUpSoldierStopsAfterKill",
            Quirk::MopUpIgnoresOrders => "MopUpIgnoresOrders",
            Quirk::AiRallyOutlivesBattle => "AiRallyOutlivesBattle",
            Quirk::BoxWrapsPastLastColumn => "BoxWrapsPastLastColumn",
            Quirk::BesiegedCastleTakesArmies => "BesiegedCastleTakesArmies",
            Quirk::SeasonSortieIsNeverAsked => "SeasonSortieIsNeverAsked",
            Quirk::EnginesCannotBeReached => "EnginesCannotBeReached",
            Quirk::SplitGarrisonIsNotCounted => "SplitGarrisonIsNotCounted",
            Quirk::WagesWaitToBeCounted => "WagesWaitToBeCounted",
        }
    }

    pub const fn summary(self) -> &'static str {
        match self {
            Quirk::HarvestIgnoresLabourCap => {
                "Weather replaces the harvest instead of scaling it"
            }
            Quirk::EventDeckParityLocksOutEvenCounties => {
                "Even-numbered counties never draw a random event"
            }
            Quirk::FoundWeaponFollowsCountyId => {
                "Found and embezzled weapons ignore the county's smithy"
            }
            Quirk::EmpireTaxHappinessWraps => {
                "Taxing a large empire hard can make it happier"
            }
            Quirk::AnyAleFillsATinyVillage => {
                "One barrel buys full ale happiness under ten people"
            }
            Quirk::InflowListHasNoBreak => {
                "A county records only its first source of newcomers"
            }
            Quirk::ExtinctCountyRecordsNegativeDeaths => {
                "A county that dies out reports negative deaths"
            }
            Quirk::AiUnrestDeadBand => {
                "AI unrest is frozen between happiness 1 and 10"
            }
            Quirk::MercenaryBandOvershoots => {
                "A band that made an offer skips the next county"
            }
            Quirk::EmptyGameIsWonBySlotZero => "An empty game is won by nobody",
            Quirk::DeadHumanCanStillWin => "You can win a game you died in",
            Quirk::MutualDestructionIsAWin => "Mutual destruction counts as a win",
            Quirk::DeadArcherKeepsShooting => "An archer who has just died can still be ordered to fire",
            Quirk::SplitShortfallGoesUneaten => {
                "Pointing the ration split at an empty store eats less food"
            }
            Quirk::FullHealthBandsGood => "A county at full health is only Good, not Perfect",
            Quirk::UpgradeForgivesUnpaidCastle => {
                "Upgrading an unfinished castle forgives what it still owed"
            }
            // Issue #111: Ai_FindStandingCropTile 0x004A689D aims inside a county already chosen [V].
            Quirk::UnsownFieldLooksSown => "Late-painted fields look grown and AI raids aim at them",
            Quirk::LostFieldCutsCropAgain => "A lost wheat field cuts the crop again each season",
            Quirk::MergeFreesMercenaryBand => {
                "Merging armies lets their mercenary band be hired twice"
            }
            Quirk::MopUpSoldierStopsAfterKill => "On Mop-Up a soldier stands still after his first kill",
            Quirk::MopUpIgnoresOrders => "A unit sent on Mop-Up ignores every later order",
            Quirk::AiRallyOutlivesBattle => "A computer lord's rally call carries over into the next battle",
            Quirk::BoxWrapsPastLastColumn => "A box dragged past the field's edge takes men from the next row",
            Quirk::BesiegedCastleTakesArmies => "An army can still join a castle under siege",
            Quirk::SeasonSortieIsNeverAsked => "A garrison that marches out at the season's end is never asked",
            Quirk::EnginesCannotBeReached => "Soldiers cannot get close enough to attack a siege engine",
            Quirk::SplitGarrisonIsNotCounted => "Soldiers split off from a garrison are not counted at once",
            Quirk::WagesWaitToBeCounted => "Wages are out of date after a split or a defence sent home",
        }
    }

    /// [D] #153: the bugs page's group; a new variant does not build without one.
    pub const fn section(self) -> Section {
        match self {
            Quirk::HarvestIgnoresLabourCap
            | Quirk::LostFieldCutsCropAgain
            | Quirk::UnsownFieldLooksSown
            | Quirk::SplitShortfallGoesUneaten
            | Quirk::AnyAleFillsATinyVillage => Section::FarmingAndFood,
            Quirk::EventDeckParityLocksOutEvenCounties
            | Quirk::FoundWeaponFollowsCountyId
            | Quirk::EmpireTaxHappinessWraps
            | Quirk::InflowListHasNoBreak
            | Quirk::ExtinctCountyRecordsNegativeDeaths
            | Quirk::AiUnrestDeadBand
            | Quirk::FullHealthBandsGood => Section::Counties,
            Quirk::UpgradeForgivesUnpaidCastle => Section::TradeAndBuilding,
            Quirk::MercenaryBandOvershoots
            | Quirk::DeadArcherKeepsShooting
            | Quirk::MergeFreesMercenaryBand
            | Quirk::MopUpSoldierStopsAfterKill
            | Quirk::MopUpIgnoresOrders
            | Quirk::AiRallyOutlivesBattle
            | Quirk::BoxWrapsPastLastColumn
            | Quirk::BesiegedCastleTakesArmies
            | Quirk::SeasonSortieIsNeverAsked
            | Quirk::EnginesCannotBeReached
            | Quirk::SplitGarrisonIsNotCounted
            | Quirk::WagesWaitToBeCounted => {
                Section::ArmiesAndBattles
            }
            Quirk::EmptyGameIsWonBySlotZero | Quirk::DeadHumanCanStillWin | Quirk::MutualDestructionIsAWin => {
                Section::Winning
            }
        }
    }

    /// Fixed in every lockstep game whatever the host chose; issues #15, #16, #21, #32.
    pub const fn fixed_online(self) -> bool {
        matches!(
            self,
            Quirk::SplitShortfallGoesUneaten
                | Quirk::FullHealthBandsGood
                | Quirk::UpgradeForgivesUnpaidCastle
                | Quirk::AiRallyOutlivesBattle
        )
    }

    /// [D] C444: changes how the original plays or its balance, so it stays off until a player ticks it or
    /// takes Enhanced. Every other switch is a plain bug, fixed for everyone unless the player keeps it.
    pub const fn changes_play(self) -> bool {
        matches!(
            self,
            Quirk::HarvestIgnoresLabourCap
                | Quirk::EventDeckParityLocksOutEvenCounties
                | Quirk::FoundWeaponFollowsCountyId
                | Quirk::EmpireTaxHappinessWraps
                | Quirk::AnyAleFillsATinyVillage
                | Quirk::AiUnrestDeadBand
                | Quirk::MercenaryBandOvershoots
                | Quirk::SplitShortfallGoesUneaten
                | Quirk::UpgradeForgivesUnpaidCastle
                | Quirk::MergeFreesMercenaryBand
                | Quirk::BesiegedCastleTakesArmies
        )
    }
}

impl Quirks {
    pub const FAITHFUL: Quirks = Quirks { bits: 0 };

    /// [D] C444: every plain bug fixed, and nothing that changes how the original plays: what a new player gets.
    pub const PLAIN: Quirks = {
        let mut m = 0u64;
        let mut i = 0;
        while i < Quirk::ALL.len() {
            if !Quirk::ALL[i].changes_play() {
                m |= 1u64 << (Quirk::ALL[i] as u32);
            }
            i += 1;
        }
        Quirks { bits: m }
    };

    /// [D] C444: the saved word says which plain bugs are kept.
    const SAYS_KEPT: u64 = 1 << 63;
    /// [D] C444: every plain bug is kept, the ones a later build learns to fix too.
    const KEEPS_ALL: u64 = 1 << 62;
    /// The plain bugs a player can keep in every game; [`Quirk::fixed_online`]'s are not theirs in a network game.
    const KEEPABLE: u64 = Quirks::PLAIN.bits & !Quirks::ONLINE;

    /// [D] C444: a plain bug is written the other way round, 1 for kept, so one this build fixes and the
    /// save's build did not reads as fixed.
    pub(crate) const fn to_wire(self) -> u64 {
        let all = if self.bits & Quirks::KEEPABLE == 0 { Quirks::KEEPS_ALL } else { 0 };
        (self.bits ^ Quirks::PLAIN.bits) | Quirks::SAYS_KEPT | all
    }

    /// [D] C444: a word without [`Quirks::SAYS_KEPT`] is from before the plain bugs were fixed for everyone, and gets them.
    pub(crate) const fn from_wire(wire: u64) -> Quirks {
        if wire & Quirks::SAYS_KEPT == 0 {
            return Quirks::from_bits(wire | Quirks::PLAIN.bits);
        }
        let bits = wire ^ Quirks::PLAIN.bits;
        Quirks::from_bits(if wire & Quirks::KEEPS_ALL == 0 { bits } else { bits & !Quirks::KEEPABLE })
    }

    pub const FIXED: Quirks = Quirks { bits: Quirks::MASK };

    pub(crate) const MASK: u64 = {
        let mut m = 0u64;
        let mut i = 0;
        while i < Quirk::ALL.len() {
            m |= 1u64 << (Quirk::ALL[i] as u32);
            i += 1;
        }
        m
    };

    pub(crate) const ONLINE: u64 = {
        let mut m = 0u64;
        let mut i = 0;
        while i < Quirk::ALL.len() {
            if Quirk::ALL[i].fixed_online() {
                m |= 1u64 << (Quirk::ALL[i] as u32);
            }
            i += 1;
        }
        m
    };

    /// This set as a network game plays it: every [`Quirk::fixed_online`] fixed.
    pub const fn online(self) -> Quirks {
        Quirks { bits: self.bits | Quirks::ONLINE }
    }

    pub const fn from_bits(bits: u64) -> Quirks {
        Quirks { bits: bits & Quirks::MASK }
    }

    pub const fn bits(self) -> u64 {
        self.bits
    }

    pub const fn reproduces(self, q: Quirk) -> bool {
        self.bits & (1u64 << q.bit()) == 0
    }

    pub const fn is_fixed(self, q: Quirk) -> bool {
        !self.reproduces(q)
    }

    pub fn set_reproduced(&mut self, q: Quirk, reproduced: bool) {
        if reproduced {
            self.bits &= !(1u64 << q.bit());
        } else {
            self.bits |= 1u64 << q.bit();
        }
    }

    pub fn toggle(&mut self, q: Quirk) {
        self.bits ^= 1u64 << q.bit();
    }

    pub fn set_all(&mut self, reproduced: bool) {
        self.bits = if reproduced { 0 } else { Quirks::MASK };
    }

    pub fn group(self) -> Group {
        if self.bits == 0 {
            Group::AllReproduced
        } else if self.bits == Quirks::MASK {
            Group::AllFixed
        } else {
            Group::Mixed
        }
    }

    pub fn tally(self) -> (usize, usize) {
        let fixed = self.bits.count_ones() as usize;
        (Quirk::ALL.len() - fixed, Quirk::ALL.len())
    }
}


/// [D] #153: the bugs page's groups, in the order it lists them; display and sound first (#108).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Section {
    ScreenAndSound,
    FarmingAndFood,
    Counties,
    TradeAndBuilding,
    ArmiesAndBattles,
    Winning,
}

impl Section {
    pub const ALL: [Section; 6] = [
        Section::ScreenAndSound,
        Section::FarmingAndFood,
        Section::Counties,
        Section::TradeAndBuilding,
        Section::ArmiesAndBattles,
        Section::Winning,
    ];

    pub const fn heading(self) -> &'static str {
        match self {
            Section::ScreenAndSound => "Screen and sound",
            Section::FarmingAndFood => "Farming and food",
            Section::Counties => "Counties and people",
            Section::TradeAndBuilding => "Trade and building",
            Section::ArmiesAndBattles => "Armies and battles",
            Section::Winning => "Winning",
        }
    }
}
