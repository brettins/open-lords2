//! #276: the bugs page's longer text for one bug, from its `docs/bugs.md` entry.
use super::Quirk;

impl Quirk {
    /// [D] #276: what the original does, then what the tick changes; three lines of `Fntl2_9.pl8` with its code.
    pub const fn detail(self) -> &'static str {
        match self {
            // B1; land/grain/actions.rs.
            Quirk::HarvestIgnoresLabourCap => {
                "With Advanced farming on, the weather ignores your reapers: one reaper in sun brings in one and a half times the whole crop. Fixed: weather scales only what the reapers cut."
            }
            // B2; event/deck.rs.
            Quirk::EventDeckParityLocksOutEvenCounties => {
                "Counties 2, 4, 6 and so on never get plague, rats or any other random event, all game long. Fixed: every county can get one."
            }
            // B3; event/effects.rs.
            Quirk::FoundWeaponFollowsCountyId => {
                "The weapon is picked by the county's number on the map, and crossbows can never be found or embezzled. Fixed: it is the weapon the county's blacksmith makes."
            }
            // B4; tax/calc.rs, realm/methods.rs, happiness/update_part.rs.
            Quirk::EmpireTaxHappinessWraps => {
                "Every county you tax hard makes all your counties less happy, by up to 15 each. Past 128 the penalty rolls over and people can end up happier. Fixed: it does not roll over."
            }
            // B10; happiness/actions.rs.
            Quirk::AnyAleFillsATinyVillage => {
                "A point of ale happiness costs a tenth of the county's people, which is nothing under ten people, so any ale gives all 5 points. Fixed: a point costs at least 1."
            }
            // B15; population/migration.rs.
            Quirk::InflowListHasNoBreak => {
                "A county keeps 16 places for the counties its newcomers came from, and the first to send people fills all 16. Fixed: each county that sends people takes one place."
            }
            // B16; population/update.rs.
            Quirk::ExtinctCountyRecordsNegativeDeaths => {
                "When the last people die, the deaths shown are the count below zero: a county of one can report minus 2. Fixed: it reports the people it had when the season began."
            }
            // B17; unrest.rs.
            Quirk::AiUnrestDeadBand => {
                "A computer lord's unrest falls at happiness 11 to 40 and rises only below 1, so from 1 to 10 it never moves toward revolt. Fixed: unrest rises below 11."
            }
            // B42; mercenary/bands.rs.
            Quirk::MercenaryBandOvershoots => {
                "A band that offers itself in the last county steps past the end of the map and waits there a season before starting over. Fixed: it goes straight round."
            }
            // B51; victory/ranking.rs.
            Quirk::EmptyGameIsWonBySlotZero => {
                "With no lord left in play, the game still crowns a winner: the unused first place in its list of lords. Fixed: nobody is crowned."
            }
            // B52; victory/ranking.rs.
            Quirk::DeadHumanCanStillWin => {
                "When a computer lord is the last one standing he is crowned, and then you are told \"Victory!\" as well. Fixed: the victory message comes only if the winner is you."
            }
            // B53; victory/outcome.rs.
            Quirk::MutualDestructionIsAWin => {
                "If you fall at the same moment as your last opponent, the game looks for opponents before it looks at you, and you win. Fixed: your own fall is checked first."
            }
            // B267; l2-sim ai/world/methods/moves.rs.
            Quirk::DeadArcherKeepsShooting => {
                "For 80 frames after an archer falls, the computer's order to shoot stands the body up to fire at half damage until it is hit again. Fixed: only living men take the order."
            }
            // B109; ration.rs.
            Quirk::SplitShortfallGoesUneaten => {
                "600 people on Triple rations with a third set to cattle and no cattle get Double on 134 sacks, where Double costs 200. Fixed: the other store pays what the empty one cannot."
            }
            // B274; health.rs.
            Quirk::FullHealthBandsGood => {
                "Health of exactly 100 falls off the top of the scale and counts as Good: 3 in 100 die, where Perfect loses nobody and makes the people happier. Fixed: 100 is Perfect."
            }
            // B279; industry/castles.rs.
            Quirk::UpgradeForgivesUnpaidCastle => {
                "Order a stone castle and then a royal one on empty stores, and you owe 400 wood and 1,000 stone for a castle that costs 800 and 3,000. Fixed: what is owed joins the new bill."
            }
            // B294; land/grain/display.rs, field/ui.rs.
            Quirk::UnsownFieldLooksSown => {
                "A wheat field painted after the sowing is drawn growing like the rest but adds no crop, and a computer lord may raid it for nothing. Fixed: only sown fields are drawn growing."
            }
            // B275; land/fertility.rs, land/grain/actions.rs.
            Quirk::LostFieldCutsCropAgain => {
                "Lose 1 of 4 sown fields in spring with 1,000 standing and the crop drops to 750, then 562, 421 and 315 as the seasons pass. Fixed: the loss is charged once."
            }
            // B309; unit/army/combine_part.rs.
            Quirk::MergeFreesMercenaryBand => {
                "Combine an army that has hired mercenaries into another, and the band is free to hire again while the new army keeps its men. Fixed: the band stays with the combined army."
            }
            // B277; l2-sim runner/orders/targeting.rs.
            Quirk::MopUpSoldierStopsAfterKill => {
                "Press Mop-Up and each soldier fights his first man, then stands where he is until an enemy walks into him. Fixed: he goes on to the nearest enemy."
            }
            // B278; l2-sim runner/movement/pathfinding.rs.
            Quirk::MopUpIgnoresOrders => {
                "Press Mop-Up, then try to move or attack with a unit: it will not obey for the rest of the battle, unless you box-select part of it. Fixed: it obeys."
            }
            // B295; l2-game engagement/fight/fight_session.rs.
            Quirk::AiRallyOutlivesBattle => {
                "A computer lord who called for a rally when a battle ended sends his first missile unit of the next battle toward the old battle's spot. Fixed: every battle starts with no call."
            }
            // B322; l2-sim runner/movement/pathfinding.rs.
            Quirk::BoxWrapsPastLastColumn => {
                "With Classic battle controls, drag a box over the side panel with the view at the field's right edge, and men in the first columns of the row below are selected too. Fixed: the box stops at the last column."
            }
            // B325; turn/engine/tick.rs.
            Quirk::SeasonSortieIsNeverAsked => {
                "When a besieged county goes independent at the season's end, its garrison marches out and no battle is asked: it stands beside the besieger. With Fight humans only? set to Yes the battle is fought instead, but its scroll is never shown. Fixed: the battle is asked of a human besieger, and a reported scroll is shown."
            }
            // B340 (#531); l2-sim runner/movement/movement.rs.
            Quirk::EnginesCannotBeReached => {
                "Send soldiers at an enemy battering ram, siege tower or catapult and they stop two cells from it; in practice only missiles and fire destroy it. Fixed: they walk up to it and attack it hand to hand until it is destroyed."
            }
            // B341 (C355); l2-kingdom divide/split_part.rs.
            Quirk::SplitGarrisonIsNotCounted => {
                "Split a castle's garrison and the soldiers who come out are left out of the county's troops until those are next counted, at the latest when the season turns. With Army foraging on, they are left out of its food too. Fixed: they are counted at once."
            }
            // B342 (C355, #508); l2-kingdom divide/split_part.rs, battle/campaign.rs.
            Quirk::WagesWaitToBeCounted => {
                "Split an army of 203 on wages of 50 and the two halves read 50 and 0. When a county's own defenders go home after a battle, your wage total still holds their wages. What you pay is right. Fixed: wages are counted at once."
            }
            // B358; l2-game engagement/siege.rs.
            Quirk::EngineMarksOutliveTheSiege => {
                "A ram, tower or catapult still standing when a siege ends leaves its ground marked as taken. In the next siege of that castle nobody can walk there, though nothing is there to see. Fixed: the ground is clear."
            }
            // B102; l2-sim fire/ignite_part.rs.
            Quirk::FireWithNoSlotNeverDies => {
                "The game keeps track of up to 100 arrows, stones and fires at once. A fire started while all 100 are in use is never put out, and burns anyone who stands in it. Fixed: that fire does not start."
            }
            // B97; industry/production.rs.
            Quirk::ForecastAtFullStaffing => {
                "With Advanced Farming on, the side panel works out a mine's or forest's next output as if everyone in the county worked there, which lowers it. What you get is right. Fixed: it counts the workers who are there."
            }
            // B339; units_tick/tick/tick/tick.rs.
            Quirk::MobCountsWhereItWas => {
                "When rebels cross into another county they still count in the old one, so an ally you ask for help says there is no enemy there. With Army foraging on, the old county feeds them too. Fixed: they count where they are."
            }
            // B347; ai/economy/taxes.rs.
            Quirk::RealmHealthOverflows => {
                "The health of a realm's counties is added up in a number that starts again from 0 after 255. Four counties at 90 count as 26 each, and the realm's score drops. Fixed: they count as 90."
            }
            // B84; siege/assault.rs.
            Quirk::RepairIsBilledAgain => {
                "Attack a damaged castle again before it is repaired, and the first attack's repairs are charged in full once more, even the part already paid and done. Fixed: only the new damage is added to the bill."
            }
            // B104; population/update.rs.
            Quirk::WaitingLetterLosesItsNumber => {
                "The letter about a plague or a wedding fever waits until you select the county. If you do that a season late it says 0 extra deaths or 0 extra births. Fixed: it keeps the number from its own season."
            }
            // B99; l2-game turn_clock/clock.rs.
            Quirk::EarlyTurnEndSpendsTheNext => {
                "With a time limit set, the clock keeps running while the other lords move. End a turn early and your next turn can start with little time left, or end the moment it begins. Fixed: every turn starts with the full time."
            }
            // B276; conquest/castle.rs.
            Quirk::BesiegedCastleTakesArmies => {
                "A computer lord's army, or one sent before the siege began, walks into a besieged castle and joins its garrison. Fixed: it is turned away as if the castle were full."
            }
        }
    }
}
