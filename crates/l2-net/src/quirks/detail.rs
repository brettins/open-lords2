//! #276: the bugs page's longer text for one bug, from its `docs/bugs.md` entry.
use super::Quirk;

impl Quirk {
    /// [D] #276, C444: one sentence for what the original does and one for the fix.
    pub const fn detail(self) -> &'static str {
        match self {
            // B1; land/grain/actions.rs.
            Quirk::HarvestIgnoresLabourCap => {
                "With Advanced farming on, the weather changes the harvest as if you had reapers for the whole crop. Fixed: The weather changes only what your reapers cut."
            }
            // B2; event/deck.rs.
            Quirk::EventDeckParityLocksOutEvenCounties => {
                "Counties 2, 4, 6 and so on never get plague, rats or any other random event. Fixed: Every county can get one."
            }
            // B3; event/effects.rs.
            Quirk::FoundWeaponFollowsCountyId => {
                "The kind of weapon found depends on the county's number, and is never a crossbow. Fixed: It is the weapon the county's blacksmith makes."
            }
            // B4; tax/calc.rs, realm/methods.rs, happiness/update_part.rs.
            Quirk::EmpireTaxHappinessWraps => {
                "If you tax enough counties hard enough, the unhappiness can turn into happiness. Fixed: More tax always means less happiness."
            }
            // B10; happiness/actions.rs.
            Quirk::AnyAleFillsATinyVillage => {
                "In a county of under ten people, any ale at all makes people as happy as ale can make them. Fixed: A small village has to be given enough ale too."
            }
            // B15; population/migration.rs.
            Quirk::InflowListHasNoBreak => {
                "When people arrive from several counties, the county keeps a record of only the first. Fixed: Every county is recorded."
            }
            // B16; population/update.rs.
            Quirk::ExtinctCountyRecordsNegativeDeaths => {
                "When the last people in a county die, the deaths can read as a minus number. Fixed: It shows how many people died."
            }
            // B17; unrest.rs.
            Quirk::AiUnrestDeadBand => {
                "At happiness 1 to 10, unrest in a computer lord's county does not grow. Fixed: Unrest grows there too."
            }
            // B42; mercenary/bands.rs.
            Quirk::MercenaryBandOvershoots => {
                "After visiting the last county on the map, a band can be hired nowhere for a season. Fixed: It goes straight on to the next county."
            }
            // B51; victory/ranking.rs.
            Quirk::EmptyGameIsWonBySlotZero => {
                "If every lord has fallen, the game crowns a lord who does not exist. Fixed: Nobody is crowned."
            }
            // B52; victory/ranking.rs.
            Quirk::DeadHumanCanStillWin => {
                "When a computer lord wins the game, you are told that you won as well. Fixed: Only the winner gets the victory message."
            }
            // B53; victory/outcome.rs.
            Quirk::MutualDestructionIsAWin => {
                "If you and your last opponent fall at the same moment, you win. Fixed: You lose."
            }
            // B267; l2-sim ai/world/methods/moves.rs.
            Quirk::DeadArcherKeepsShooting => {
                "A computer lord's archer who has just been killed can stand up and shoot again. Fixed: A dead archer cannot shoot."
            }
            // B109; ration.rs.
            Quirk::SplitShortfallGoesUneaten => {
                "If part of the ration is cattle and you have none, people eat as well for less grain. Fixed: The grain has to make up what the cattle cannot."
            }
            // B274; health.rs.
            Quirk::FullHealthBandsGood => {
                "A county with full health is treated as Good, so people still die there. Fixed: Full health is Perfect."
            }
            // B279; industry/castles.rs.
            Quirk::UpgradeForgivesUnpaidCastle => {
                "Order a bigger castle before the first is paid for, and you never pay the rest of the first. Fixed: What you owe is added to the new bill."
            }
            // B294; land/grain/display.rs, field/ui.rs.
            Quirk::UnsownFieldLooksSown => {
                "A field you set to grain after the sowing is drawn full of wheat but gives no crop. Fixed: Only sown fields are drawn with wheat."
            }
            // B275; land/fertility.rs, land/grain/actions.rs.
            Quirk::LostFieldCutsCropAgain => {
                "If you lose a sown field, the crop shrinks that season and every season until harvest. Fixed: It shrinks once."
            }
            // B309; unit/army/combine_part.rs.
            Quirk::MergeFreesMercenaryBand => {
                "Combine an army that has mercenaries into another, and the same band can be hired again. Fixed: The band stays hired while it is in your army."
            }
            // B277; l2-sim runner/orders/targeting.rs.
            Quirk::MopUpSoldierStopsAfterKill => {
                "Each soldier on Mop-Up kills one enemy and then stands still. Fixed: He goes on to the nearest enemy."
            }
            // B278; l2-sim runner/movement/pathfinding.rs.
            Quirk::MopUpIgnoresOrders => {
                "Once you press Mop-Up, the unit will not move or attack when you tell it to, until the battle ends. Fixed: It obeys you."
            }
            // B295; l2-game engagement/fight/fight_session.rs.
            Quirk::AiRallyOutlivesBattle => {
                "A computer lord's archers can start a battle by walking to where the last one was fought. Fixed: They ignore the last battle."
            }
            // B322; l2-sim runner/movement/pathfinding.rs.
            Quirk::BoxWrapsPastLastColumn => {
                "With Classic battle controls, a box dragged over the side panel can also select men at the far edge. Fixed: It selects only the men inside it."
            }
            // B325; turn/engine/tick.rs.
            Quirk::SeasonSortieIsNeverAsked => {
                "If a county you besiege goes independent, its garrison marches out and no battle starts. Fixed: You are asked whether to fight it."
            }
            // B340 (#531); l2-sim runner/movement/movement.rs.
            Quirk::EnginesCannotBeReached => {
                "Soldiers sent at a ram, siege tower or catapult stop short of it and do nothing. Fixed: They walk up to it and attack it."
            }
            // B341 (C355); l2-kingdom divide/split_part.rs.
            Quirk::SplitGarrisonIsNotCounted => {
                "Soldiers you take out of a castle are not counted in the county's troops right away. Fixed: They are counted at once."
            }
            // B342 (C355, #508); l2-kingdom divide/split_part.rs, battle/campaign.rs.
            Quirk::WagesWaitToBeCounted => {
                "After you split an army, one half shows all of the wages and the other shows 0. Fixed: Each half shows its own wages."
            }
            // B358; l2-game engagement/siege.rs.
            Quirk::EngineMarksOutliveTheSiege => {
                "Where a siege engine stood when a siege ended, nobody can walk in the next siege of that castle. Fixed: The ground is clear."
            }
            // B102; l2-sim fire/ignite_part.rs.
            Quirk::FireWithNoSlotNeverDies => {
                "In a battle with many arrows and fires, a new fire can start that never goes out. Fixed: That fire does not start."
            }
            // B97; industry/production.rs.
            Quirk::ForecastAtFullStaffing => {
                "With Advanced farming on, the side panel can show less than a mine or forest will make. Fixed: It shows what you will get."
            }
            // B339; units_tick/tick/tick/tick.rs.
            Quirk::MobCountsWhereItWas => {
                "When rebels cross a border, the county they left still counts them, and may still feed them. Fixed: They count in the county they are in."
            }
            // B347; ai/economy/taxes.rs.
            Quirk::RealmHealthOverflows => {
                "Once you hold several healthy counties, your score for health can drop sharply. Fixed: Healthy counties always add to your score."
            }
            // B84; siege/assault.rs.
            Quirk::RepairIsBilledAgain => {
                "If a damaged castle is attacked again, you pay for the first repairs a second time. Fixed: Only the new damage is added to what you owe."
            }
            // B104; population/update.rs.
            Quirk::WaitingLetterLosesItsNumber => {
                "If you select the county a season late, its letter says that 0 people died or were born. Fixed: It shows the right number."
            }
            // B99; l2-game turn_clock/clock.rs.
            Quirk::EarlyTurnEndSpendsTheNext => {
                "The clock keeps running while the other lords move, so your next turn can be over as it starts. Fixed: Every turn starts with the full time."
            }
            // B108 (C427); l2-game screens/saveload/screen/methods.rs.
            Quirk::LoadKeepsLastMoveCosts => {
                "On the first turn after a load, merchants barely move and computer lords' armies can stay put. Fixed: They move as on any other turn."
            }
            // B14; l2-kingdom industry/wages.rs.
            Quirk::ShortWageBillIsFree => {
                "If your treasury cannot cover all the wages, you pay nothing and keep what you have. Fixed: You pay as much as you have."
            }
            // B8; l2-sim runner/simulation/queries.rs.
            Quirk::ThirteenthUnitDeploysWithEnemy => {
                "If you defend with more than twelve units, the thirteenth and later ones start among the enemy. Fixed: They start with your own men."
            }
            // B76; l2-game command/battle.rs.
            Quirk::AutocalcRevivesTheDead => {
                "In single player, Autocalc during a battle also counts the soldiers who have died in it. Fixed: It counts only the soldiers still standing."
            }
            // B381; l2-game command/battle.rs.
            Quirk::GivingUpIgnoresTheBattle => {
                "Each one only compares the two armies and the castle, so Surrender can save a castle you are losing. Fixed: Autocalc fights on, half a retreating army escapes, and Surrender gives up the castle."
            }
            // B276; conquest/castle.rs.
            Quirk::BesiegedCastleTakesArmies => {
                "A computer lord's army, or one already on its way, can join the garrison during a siege. Fixed: The army is turned away."
            }
        }
    }
}
