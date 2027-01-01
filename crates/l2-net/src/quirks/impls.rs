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
        Quirk::ShortWageBillIsFree,
        Quirk::ThirteenthUnitDeploysWithEnemy,
        Quirk::EngineMarksOutliveTheSiege,
        Quirk::FireWithNoSlotNeverDies,
        Quirk::ForecastAtFullStaffing,
        Quirk::MobCountsWhereItWas,
        Quirk::RealmHealthOverflows,
        Quirk::RepairIsBilledAgain,
        Quirk::WaitingLetterLosesItsNumber,
        Quirk::EarlyTurnEndSpendsTheNext,
        Quirk::LoadKeepsLastMoveCosts,
        Quirk::AutocalcRevivesTheDead,
        Quirk::GivingUpIgnoresTheBattle,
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
            Quirk::ShortWageBillIsFree => "B14",
            Quirk::ThirteenthUnitDeploysWithEnemy => "B8",
            Quirk::EngineMarksOutliveTheSiege => "B358",
            Quirk::FireWithNoSlotNeverDies => "B102",
            Quirk::ForecastAtFullStaffing => "B97",
            Quirk::MobCountsWhereItWas => "B339",
            Quirk::RealmHealthOverflows => "B347",
            Quirk::RepairIsBilledAgain => "B84",
            Quirk::WaitingLetterLosesItsNumber => "B104",
            Quirk::EarlyTurnEndSpendsTheNext => "B99",
            Quirk::LoadKeepsLastMoveCosts => "B108",
            Quirk::AutocalcRevivesTheDead => "B76",
            Quirk::GivingUpIgnoresTheBattle => "B381",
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
            Quirk::ShortWageBillIsFree => "ShortWageBillIsFree",
            Quirk::ThirteenthUnitDeploysWithEnemy => "ThirteenthUnitDeploysWithEnemy",
            Quirk::EngineMarksOutliveTheSiege => "EngineMarksOutliveTheSiege",
            Quirk::FireWithNoSlotNeverDies => "FireWithNoSlotNeverDies",
            Quirk::ForecastAtFullStaffing => "ForecastAtFullStaffing",
            Quirk::MobCountsWhereItWas => "MobCountsWhereItWas",
            Quirk::RealmHealthOverflows => "RealmHealthOverflows",
            Quirk::RepairIsBilledAgain => "RepairIsBilledAgain",
            Quirk::WaitingLetterLosesItsNumber => "WaitingLetterLosesItsNumber",
            Quirk::EarlyTurnEndSpendsTheNext => "EarlyTurnEndSpendsTheNext",
            Quirk::LoadKeepsLastMoveCosts => "LoadKeepsLastMoveCosts",
            Quirk::AutocalcRevivesTheDead => "AutocalcRevivesTheDead",
            Quirk::GivingUpIgnoresTheBattle => "GivingUpIgnoresTheBattle",
        }
    }

    pub const fn summary(self) -> &'static str {
        match self {
            Quirk::HarvestIgnoresLabourCap => "The weather can bring in more grain than your reapers cut",
            Quirk::EventDeckParityLocksOutEvenCounties => "Every second county never has a random event",
            Quirk::FoundWeaponFollowsCountyId => "Found weapons do not match the county's blacksmith",
            Quirk::EmpireTaxHappinessWraps => "Very high taxes in many counties can make people happier",
            Quirk::AnyAleFillsATinyVillage => "Any ale at all fully cheers a village of under ten people",
            Quirk::InflowListHasNoBreak => "The record of where newcomers came from keeps only one county",
            Quirk::ExtinctCountyRecordsNegativeDeaths => "A county that dies out shows a minus number of deaths",
            Quirk::AiUnrestDeadBand => "A computer lord's county at happiness 1 to 10 will not revolt",
            Quirk::MercenaryBandOvershoots => "Mercenaries go missing for a season after the last county",
            Quirk::EmptyGameIsWonBySlotZero => "With every lord fallen, the game still names a winner",
            Quirk::DeadHumanCanStillWin => "You can be told \"Victory!\" after a computer lord has won",
            Quirk::MutualDestructionIsAWin => "Falling together with your last opponent counts as a win",
            Quirk::DeadArcherKeepsShooting => "Dead archers can get up and shoot",
            Quirk::SplitShortfallGoesUneaten => "Rations set to an empty store feed people for less food",
            Quirk::FullHealthBandsGood => "Full health counts as Good instead of Perfect",
            Quirk::UpgradeForgivesUnpaidCastle => "Upgrading an unpaid castle cancels part of its bill",
            Quirk::UnsownFieldLooksSown => "Grain painted after the sowing looks grown when it is not",
            Quirk::LostFieldCutsCropAgain => "Losing a sown field cuts the crop again every season",
            Quirk::MergeFreesMercenaryBand => "Combining armies lets the same mercenaries be hired twice",
            Quirk::MopUpSoldierStopsAfterKill => "On Mop-Up a soldier stops after killing one man",
            Quirk::MopUpIgnoresOrders => "After Mop-Up a unit ignores your orders",
            Quirk::AiRallyOutlivesBattle => "A computer lord's archers can head for the last battle's spot",
            Quirk::BoxWrapsPastLastColumn => "A selection box can pick up men across the field",
            Quirk::BesiegedCastleTakesArmies => "An army can walk into a castle that is under siege",
            Quirk::SeasonSortieIsNeverAsked => "You are not asked to fight a garrison that comes out",
            Quirk::EnginesCannotBeReached => "Soldiers cannot get close enough to attack a siege engine",
            Quirk::SplitGarrisonIsNotCounted => "Soldiers split from a garrison are missing from the count",
            Quirk::WagesWaitToBeCounted => "Wages shown are wrong after splitting an army",
            Quirk::ShortWageBillIsFree => "A lord one crown short of the wages pays nothing at all",
            Quirk::ThirteenthUnitDeploysWithEnemy => "A defender's thirteenth unit starts among the enemy",
            Quirk::EngineMarksOutliveTheSiege => "A siege engine left behind blocks the ground in the next siege",
            Quirk::FireWithNoSlotNeverDies => "A fire can burn until the battle ends",
            Quirk::ForecastAtFullStaffing => "A mine or forest can forecast less than it will make",
            Quirk::MobCountsWhereItWas => "Rebels are counted in the county they have just left",
            Quirk::RealmHealthOverflows => "A realm of healthy counties can be scored as if it were sick",
            Quirk::RepairIsBilledAgain => "A second assault bills the first one's castle repairs again",
            Quirk::WaitingLetterLosesItsNumber => "A plague or wedding letter opened late shows 0 people",
            // Turn_Tick 0x0049A010.
            Quirk::EarlyTurnEndSpendsTheNext => "With a time limit, ending a turn early can end your next one at once",
            Quirk::LoadKeepsLastMoveCosts => "Merchants and computer lords' armies lose a turn after a load",
            Quirk::AutocalcRevivesTheDead => "Autocalc during a battle brings dead soldiers back",
            Quirk::GivingUpIgnoresTheBattle => "Autocalc, Retreat and Surrender ignore the battle so far",
        }
    }

    /// [D] #153: the bugs page's group; a new variant does not build without one.
    pub const fn section(self) -> Section {
        if self.changes_play() {
            return Section::RuleChanges;
        }
        match self {
            Quirk::HarvestIgnoresLabourCap
            | Quirk::LostFieldCutsCropAgain
            | Quirk::SplitShortfallGoesUneaten
            | Quirk::AnyAleFillsATinyVillage
            | Quirk::EventDeckParityLocksOutEvenCounties
            | Quirk::FoundWeaponFollowsCountyId
            | Quirk::EmpireTaxHappinessWraps
            | Quirk::AiUnrestDeadBand
            | Quirk::MobCountsWhereItWas
            | Quirk::RepairIsBilledAgain
            | Quirk::UpgradeForgivesUnpaidCastle
            | Quirk::ShortWageBillIsFree
            | Quirk::FullHealthBandsGood => Section::Counties,
            Quirk::MercenaryBandOvershoots
            | Quirk::DeadArcherKeepsShooting
            | Quirk::ThirteenthUnitDeploysWithEnemy
            | Quirk::MergeFreesMercenaryBand
            | Quirk::MopUpSoldierStopsAfterKill
            | Quirk::MopUpIgnoresOrders
            | Quirk::AiRallyOutlivesBattle
            | Quirk::BoxWrapsPastLastColumn
            | Quirk::BesiegedCastleTakesArmies
            | Quirk::SeasonSortieIsNeverAsked
            | Quirk::EnginesCannotBeReached
            | Quirk::EngineMarksOutliveTheSiege
            | Quirk::FireWithNoSlotNeverDies
            | Quirk::AutocalcRevivesTheDead
            | Quirk::GivingUpIgnoresTheBattle => Section::Battles,
            Quirk::EarlyTurnEndSpendsTheNext | Quirk::LoadKeepsLastMoveCosts => Section::StuckOrLost,
            Quirk::EmptyGameIsWonBySlotZero
            | Quirk::DeadHumanCanStillWin
            | Quirk::MutualDestructionIsAWin
            | Quirk::RealmHealthOverflows => Section::Winning,
            Quirk::InflowListHasNoBreak
            | Quirk::ExtinctCountyRecordsNegativeDeaths
            | Quirk::ForecastAtFullStaffing
            | Quirk::SplitGarrisonIsNotCounted
            | Quirk::WagesWaitToBeCounted
            | Quirk::WaitingLetterLosesItsNumber => Section::Words,
            Quirk::UnsownFieldLooksSown => Section::DrawingAndSound,
        }
    }

    /// Fixed in every lockstep game whatever the host chose; issues #15, #16, #17, #21, #32.
    /// #17 leaves the AI-only and luck-of-the-start ones (B2, B3, B267) to the host.
    pub const fn fixed_online(self) -> bool {
        matches!(
            self,
            Quirk::SplitShortfallGoesUneaten
                | Quirk::EmpireTaxHappinessWraps
                | Quirk::AnyAleFillsATinyVillage
                | Quirk::ShortWageBillIsFree
                | Quirk::ThirteenthUnitDeploysWithEnemy
                | Quirk::EmptyGameIsWonBySlotZero
                | Quirk::DeadHumanCanStillWin
                | Quirk::MutualDestructionIsAWin
                | Quirk::FullHealthBandsGood
                | Quirk::UpgradeForgivesUnpaidCastle
                | Quirk::AiRallyOutlivesBattle
                | Quirk::GivingUpIgnoresTheBattle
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
                | Quirk::ShortWageBillIsFree
                | Quirk::ThirteenthUnitDeploysWithEnemy
                | Quirk::GivingUpIgnoresTheBattle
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


/// [D] #153, C444: the bugs page's groups in its order, the ones that hurt a player most first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Section {
    Battles,
    StuckOrLost,
    Winning,
    Counties,
    Words,
    DrawingAndSound,
    /// C444: [`Quirk::changes_play`]'s, whatever they touch.
    RuleChanges,
}

impl Section {
    pub const ALL: [Section; 7] = [
        Section::Battles,
        Section::StuckOrLost,
        Section::Winning,
        Section::Counties,
        Section::Words,
        Section::DrawingAndSound,
        Section::RuleChanges,
    ];

    pub const fn heading(self) -> &'static str {
        match self {
            Section::Battles => "Battles and sieges",
            Section::StuckOrLost => "Getting stuck, or losing a message or a turn",
            Section::Winning => "Winning and losing",
            Section::Counties => "Counties and castles",
            Section::Words => "Wrong words and numbers",
            Section::DrawingAndSound => "Drawing and sound",
            Section::RuleChanges => "Rule changes (your choice)",
        }
    }
}
