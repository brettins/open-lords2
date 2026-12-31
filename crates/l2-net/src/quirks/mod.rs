//! **The original's defects, as switches** — and why they live in the
//! netcode crate.
//!
//! This project reproduces *Lords of the Realm II* including its bugs
//! (`docs/bugs.md`), and the owner's standing intent is that a player can turn
//! them off: *"definitely keep track of bugs though we will likely fix them in
//! a menu option to have them on or off."* This is the value behind that menu.
//!
//! # Why here
//!
//! A quirk changes what the simulation computes. That makes it part of the
//! **lockstep contract**, in exactly the sense [`crate::Pcg32`] and
//! [`crate::Canonical`] are: two peers that disagree about it produce different
//! states from identical commands. `docs/netcode.md` D-12 — *"the ruleset is
//! part of the version"* — is about a mod set, and a quirk set is the same
//! argument with a different noun.
//!
//! It is also the only place it can go. `l2-kingdom`, `l2-sim`, `l2-view` and
//! `l2-game` all carry reproduced defects, and `l2-net` is the one crate every
//! one of them can see. Putting the enum in `l2-kingdom` would split the group
//! switch across two crates that cannot name each other's halves, and a
//! tri-state parent over two lists is a tri-state parent that will one day
//! disagree with itself.
//!
//! It is a claim that they
//! are part of the agreed configuration, which is what this crate is for. See
//! `docs/decisions.md` C62.
//!
//! # The sense is inverted, deliberately
//!
//! A set bit means the quirk is **fixed** — the bug is *not* reproduced. So
//! [`Quirks::FAITHFUL`], which is what the original does and what this project
//! ships, is the integer **zero**.
//!
//! That looks backwards for about ten seconds and then pays for itself twice:
//!
//! * **The default is byte-stable forever.** `Quirks` goes into the save body
//! and the per-tick digest as one `u64`. Adding a quirk next month does not
//!   change the bytes a faithful game writes, so it costs no save-format
//!   version bump — where a "1 means reproduce" bitset would need the mask
//!   widened, and every old save reinterpreted, on every addition.
//!
//! * **An unknown bit reads as faithful.** A save written by an older build has
//!   0 in the slot a newer build has just defined, and 0 is the original's
//!   behaviour — which is the answer that cannot be wrong, because it is the
//!   answer the original gives.
//!
//! `docs/bugs.md` §6.3 asked for *"a single `Quirks` value — a struct of named
//! `bool`s, or a bitfield with a documented assignment and room to grow"*, and
//! required the bump be paid once. This is the bitfield, and the inversion is
//! how it is paid once per bug.
//!
//! # Determinism
//!
//! [`Quirks`] is a `Copy` integer. no set, and nothing to
//! iterate in hash order — `docs/netcode.md` D-4. [`Quirk::ALL`] is a slice in
//! declaration order, which is also bit order, and every walk of the quirk set
//! anywhere in the workspace goes through it.
//!
//! # The rule this module exists to enforce
//!
//! **A quirk that nothing reads is worse than no quirk**, because a checkbox
//! claims a behaviour is configurable. Every variant of [`Quirk`] is read by
//! the simulation and has a test that flips it and observes a different answer:
//!
//! `crates/l2-testkit/tests/quirks_catalogue/main.rs` reads this file and
//! `docs/bugs.md` as text and fails on a variant nothing calls `reproduces(` on,
//! and `crates/l2-kingdom/tests/quirks/main.rs` flips each one and watches the
//! simulation give a different answer.
//!
//! Catalogue entries that cannot be switched off for a reasonable price are
//! **not** variants here — they are rows in that catalogue marked unswitchable,
//! with the reason written down.

mod detail;
mod impls;
pub use impls::Section;

use crate::canonical::{Canonical, CodecError, Decode, Encode, Reader};

/// One switchable defect of the original.
///
/// The discriminant **is** the bit position in [`Quirks`], and it is written
/// out explicitly for that reason: a variant reordered silently would change
/// what every existing save means. `the_bit_positions_are_pinned` asserts each
/// one.
///
/// Every variant names the `docs/bugs.md` entry it switches and the original
/// function it reproduces, because a feature we implement must name the
/// original function it reproduces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Quirk {
    /// **B1** — the harvest weather band throws away the labour cap.
    ///
    /// `Grain_Harvest` (`0x0044D1E5`). Four of the six bands overwrite the
    /// labour-capped figure with a multiple of the *standing* crop,
    /// that sends one reaper into a sunny field reaps 150 % of everything it
    /// grew. Only bites with *Advanced Farming* on.
    HarvestIgnoresLabourCap = 0,

    /// **B2** — half the counties can never draw a random event.
    ///
    /// `Event_DealAll` / `0x00448822 MOV EAX,[0x0058FD60] / ADD EAX,EAX`. The
    /// deck's seed is always even, the wrap resets to an even index, and every
    /// filled slot is odd — so counties 2, 4, 6 … are exempt from every event
    /// in the game.
    EventDeckParityLocksOutEvenCounties = 1,

    /// **B3** — the weapon a county finds is chosen by its county number.
    ///
    /// `FUN_0044938C` (*"Weapons found."*) and `FUN_00449688`
    /// (*"Corruption."*) index the realm's weapon array with
    /// `(countyId & 3) + 1` instead of the county's own weapon type at
    /// `+0x290`. Crossbows can never be found or stolen.
    FoundWeaponFollowsCountyId = 2,

    /// **B4** — the empire tax happiness term is summed into a signed byte.
    ///
    /// `Tax_SumEmpireHappiness` (`0x0044B99A`) sums up to −240 into a signed
    /// byte and nothing clamps it, so taxing a large empire hard enough can
    /// make its people happier. County `+0x0E` and `+0x0C` wrap too (`0x0044B76E`, `0x0044BB4E`).
    EmpireTaxHappinessWraps = 3,

    /// **B10** — any ale at all buys the full five happiness in a village
    /// under ten people. `Ale_Apply` (`0x00428C42`) walks rungs of
    /// `crowns >= rung * (population / 10)`; below ten people the step is 0 and
    /// the top rung passes.
    AnyAleFillsATinyVillage = 4,

    // Bit 5 retired, never reuse: B11a retracted, `Merchant_Trade` `0x004284CE` is reached with
    // realm 0 only from `Ai_BuyGood` `0x004A4B12`, behind its purse test (#299).

    // Bit 6 retired, never reuse: B12 retracted, `Industry_ToggleFromMap`
    // `0x0043D309` calls the guarded share setter again with the new switch.

    /// **B15** — the migration inflow list is written with no `break`,
    /// county's sixteen `inflowSources` bytes hold one repeated value and
    /// `largestInflow` is the first source's (`Migration_UpdateAll`, `0x0044A6BA`).
    InflowListHasNoBreak = 7,

    /// **B16** — a county that dies out records a wrong death count. `deaths =
    /// pop` after `pop` has been driven below one.
    ///
    /// **Negative on the season it dies, as `docs/bugs.md` says**: a county of
    /// one at no happiness in the worst band records −2, and an empty county goes
    /// on recording a negative number every season after. This note used to say
    /// the season of death lands on exactly 0 and only the next season goes
    /// negative; that was our own comparison of the *unscaled* birth rate against
    /// the death rate, not the original's (C170). Both cases are
    /// switched here and asserted in `crates/l2-kingdom/tests/quirks/main.rs`.
    ExtinctCountyRecordsNegativeDeaths = 8,

    /// **B17** — the AI unrest ladder has a dead band from happiness 1 to 10.
    ///
    /// `Unrest_UpdateAll` (`0x0044AA41`): ≥ 41 resets, 11 … 40 walks down,
    /// below 1 walks up — and 1 … 10 does nothing at all, so an AI county deep
    /// in revolt territory has its unrest frozen.
    AiUnrestDeadBand = 9,

    /// **B42** — a mercenary band overshoots a county after making an offer.
    ///
    /// The second `nextCounty++` has no wrap guard, so the band sits at
    /// `countyCount + 1` for a season and loses a county from its circuit.
    MercenaryBandOvershoots = 10,

    /// **B51** — a game with nobody in play is won by the array slot.
    ///
    /// `Score_RankRealms` (`0x0049AA0E`): leader and trailer are both 0,
    /// `0 == 0` passes, and the original crowns `g_realms[0]`
    /// realm.
    EmptyGameIsWonBySlotZero = 11,

    /// **B52** — the human can win a game in which the human is dead. When the
    /// last realm standing is an AI, the first call sends group 195 and sets
    /// the one-shot guard `+0xED`; the *next* call takes the other branch and
    /// sends the human group 225 *"Victory!"*.
    DeadHumanCanStillWin = 12,

    /// **B53** — dying at the same moment as the last opponent is scored a
    /// win, because the opponents test is checked before the is-it-me test.
    MutualDestructionIsAWin = 13,

    /// **B267** — `Order_ShootAtUnit` (`0x0048C974`) tests
    /// `owner != 0` only, so a body still counting down stands up and shoots.
    DeadArcherKeepsShooting = 14,

    /// **B109** — a ration split aimed at an empty store eats less food.
    /// `Ration_Apply` (`0x0044DF5F`) caps each side of the split at its store and
    /// moves no shortfall across. Always fixed online ([`Quirk::fixed_online`]).
    SplitShortfallGoesUneaten = 15,

    /// **B274** — a county at full health is banded Good, not Perfect.
    /// `Table_Lookup(meter, g_healthBandLadder, 5, 3)` in `Health_UpdateAll`
    /// (`0x0044BD9F`) is strict, so 100 matches no row and takes the fallback.
    /// Always fixed online ([`Quirk::fixed_online`]).
    FullHealthBandsGood = 16,

    /// **B279** — an upgrade credits the full bill of an unfinished castle and
    /// forgives what it still owed. `Castle_Order` (`0x00436D02`) subtracts
    /// `g_castleMaterial[castleType-1]` and overwrites `+0x1D0`/`+0x1D4`.
    /// Always fixed online ([`Quirk::fixed_online`]).
    UpgradeForgivesUnpaidCastle = 17,

    /// **B294** — wheat painted after the sowing is drawn at the sown crop's stage.
    /// `FUN_00469D21(county, band, variant, 2, 0x0E)` at `0x0044CF3B` sweeps
    /// every grain tile; `Ai_FindStandingCropTile` (`0x004A689D`) then aims
    /// raids at it.
    UnsownFieldLooksSown = 18,

    /// **B275** — a grain field lost after the sowing is charged again at every
    /// later grain step. `Grain_FieldShare` (`0x0044D281`) divides by `+0x202`,
    /// which no loss lowers.
    LostFieldCutsCropAgain = 19,

    /// **B309** — merging an army frees its mercenary band while the survivor keeps
    /// the men. `Army_Combine` (`0x004AA181`) copies `+0x195`..`+0x197` to the survivor and leaves
    /// them on the absorbed army, whose `Army_Destroy` runs `Mercenary_Release` (`0x004AC6FE`).
    MergeFreesMercenaryBand = 20,

    /// **B277** — on Mop-Up a soldier stops after his first kill.
    /// `BattleMan_StateChase` (`0x00483E55`, `00480000.c:1661-1669`) re-chooses only
    /// when `target.owner == 0`; a corpse keeps its owner for 80 frames, so it sees state 2 and stands. [D]
    MopUpSoldierStopsAfterKill = 21,

    /// **B278** — a unit on Mop-Up ignores every later order. `Battle_ChargeAll`
    /// (`0x0047A76D`) sets `halted`, which `BattleUnit_NeedsReform` (`0x00489654`) refuses
    /// to reform; only the AI's field orders clear it. [D]
    MopUpIgnoresOrders = 22,

    /// **B295** — an AI rally request outlives its battle. `Battle_Start`
    /// (`0x004778A0`) leaves `g_aiRallyRequest` (`0x0056D89C`) and its point
    /// (`0x00522F70`/`74`) alone [D on the writers and the missing clear; I on the effect]. Always fixed online ([`Quirk::fixed_online`]).
    AiRallyOutlivesBattle = 23,

    /// **B322** — a drag box dragged past the field's last column selects men from the next row.
    /// `BattleMen_SelectInBox` (`0x00479B58`) walks `(y * 0x50 + x) * 8` and never clamps the far column.
    BoxWrapsPastLastColumn = 24,

    /// **B276** — an army arriving at its own besieged castle joins the garrison.
    /// `Army_GarrisonApply` (`0x004A79A3`) tests only room; the siege test is in the human's
    /// order callback `MoveOrder_ConfirmGarrison` (`0x004A9372`).
    BesiegedCastleTakesArmies = 25,

    /// **B325** — a sortie raised by the season's end is never asked, and a reported one loses its scroll.
    /// `Battle_BeginFromCampaign` (`0x004A7158`) opens screen `0x12` inside `Turn_Tick` phase 7,
    /// and the season fade `FUN_004B0CB4` overwrites `g_screenId` in the same call.
    SeasonSortieIsNeverAsked = 26,

    /// **B340** — a man rarely gets beside a siege engine `[I]`. `Cell_TryEnter` (`0x00490A44`) refuses the `0x80` that
    /// `FUN_0049207E` (`0x0049207E`) writes on an engine's 3 x 3 `[V]`.
    EnginesCannotBeReached = 27,

    /// **B341** — `Army_Split` (`0x00437FD7`) never calls `Army_RecountCountyTroops` (`0x004AD6C0`), so men split off
    /// a garrison are missing from the county's troops until something else counts `[V]`.
    SplitGarrisonIsNotCounted = 28,

    /// **B342** — `Army_Split` (`0x00437FD7`) and `Defence_Disband` (`0x004ABA5A`) never call `Wages_ForRealm`
    /// (`0x004AD495`) `[V]`.
    WagesWaitToBeCounted = 29,

    // Bits 30 to 32 are taken by open branches: B108, B14 and B8.

    /// **B358** — an engine left standing blocks its cells in the next assault. `Castle_SaveRuins` (`0x004AE968`) keeps
    /// `FUN_0049207E`'s `0x80` marks and `Castle_LoadRuins` (`0x004AEA70`) puts them back with no engine there `[V]`.
    EngineMarksOutliveTheSiege = 33,

    /// **B102** — `FUN_00485675` (`0x00485675`) sets a cell burning without testing that `Missile_Spawn` found a
    /// record to count the fire down `[V]`.
    FireWithNoSlotNeverDies = 34,

    /// **B97** — `Industry_LabourEstimate` (`0x0044F318`) forecasts with the search loop's last efficiency, a full
    /// workforce's `[V]`.
    ForecastAtFullStaffing = 35,

    /// **B339** — `PeasantMob_Tick` (`0x00465486`) recounts before it writes the mob's new county `[V]`.
    MobCountsWhereItWas = 36,

    /// **B347** — `Realm_UpdateTotals` (`0x0049D1E0`) sums the counties' health in one byte `[V]`.
    RealmHealthOverflows = 37,

    /// **B84** — `Siege_RestoreCastleDamage` (`0x004787A4`) puts the last siege's counts back, and
    /// `Siege_RecordCastleDamage` (`0x004784CA`) bills them again `[V]`.
    RepairIsBilledAgain = 38,

    /// **B104** — `Population_UpdateAll` (`0x00449EF3`) zeroes county `+0x2F8` while its letter still waits `[V]`.
    WaitingLetterLosesItsNumber = 39,

    /// **B99** — `Turn_Tick` (`0x0049A010`) counts the time limit down before it restarts it, and its phase-2 arm
    /// clears the restart before a siege assault `[D]`.
    EarlyTurnEndSpendsTheNext = 40,
}

/// **Which of the original's defects this game reproduces.**
///
/// A set bit means the quirk is *fixed*; [`Quirks::FAITHFUL`] is zero. See the
/// module documentation for why round that way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Quirks {
    /// One bit per [`Quirk`], at [`Quirk::bit`]. Bits above the defined set are
    /// **always zero** — [`Quirks::from_bits`] masks them off,
    /// newer build loaded by an older one cannot smuggle in a flag this build
    /// would not otherwise honour.
    ///
    /// codec-via: `Quirks::from_wire`, so the name does not appear in `decode`.
    bits: u64,
}

/// What a tri-state parent control shows.
///
/// Three states, because "all fixed" and "all reproduced" are both pure and a
/// player who has changed one child needs to see that the parent no longer
/// speaks for the group. `docs/decisions.md` C26's lesson applies to the
/// transitions between them, not only to the states: a child changed while the
/// parent is on, and every child changed back so the parent returns to a pure
/// state, are the two that a fixture testing one value never sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Every quirk reproduced — the original's behaviour, and the default.
    AllReproduced,
    /// Every quirk fixed.
    AllFixed,
    /// Some of each.
    Mixed,
}

/// One `u64`, little-endian, in the save body and in the per-tick digest.
///
/// It is deliberately **not** a run of bools: a bitfield's width does not
/// change when a quirk is added, which is what keeps `docs/bugs.md` §6.3's
/// *"one save-format version per bug"* from happening.
impl Encode for Quirks {
    fn encode(&self, out: &mut Canonical) {
        out.u64(self.to_wire());
    }
}

impl Decode for Quirks {
    fn decode(input: &mut Reader<'_>) -> Result<Quirks, CodecError> {
        Ok(Quirks::from_wire(input.u64()?))
    }
}

#[cfg(test)]
#[path = "wire_tests.rs"]
mod wire_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// **The bit assignment is a wire format.** A variant that moved would
    /// change what every existing save means, silently and in the direction of
    /// a different game.
    #[test]
    fn the_bit_positions_are_pinned() {
        assert_eq!(Quirk::HarvestIgnoresLabourCap.bit(), 0);
        assert_eq!(Quirk::EventDeckParityLocksOutEvenCounties.bit(), 1);
        assert_eq!(Quirk::FoundWeaponFollowsCountyId.bit(), 2);
        assert_eq!(Quirk::EmpireTaxHappinessWraps.bit(), 3);
        assert_eq!(Quirk::AnyAleFillsATinyVillage.bit(), 4);
        assert!(Quirk::ALL.iter().all(|q| q.bit() != 5), "bit 5 is B11a's, retired");
        assert!(Quirk::ALL.iter().all(|q| q.bit() != 6), "bit 6 is B12's, retired");
        assert_eq!(Quirk::InflowListHasNoBreak.bit(), 7);
        assert_eq!(Quirk::ExtinctCountyRecordsNegativeDeaths.bit(), 8);
        assert_eq!(Quirk::AiUnrestDeadBand.bit(), 9);
        assert_eq!(Quirk::MercenaryBandOvershoots.bit(), 10);
        assert_eq!(Quirk::EmptyGameIsWonBySlotZero.bit(), 11);
        assert_eq!(Quirk::DeadHumanCanStillWin.bit(), 12);
        assert_eq!(Quirk::MutualDestructionIsAWin.bit(), 13);
        assert_eq!(Quirk::DeadArcherKeepsShooting.bit(), 14);
        assert_eq!(Quirk::SplitShortfallGoesUneaten.bit(), 15);
        assert_eq!(Quirk::FullHealthBandsGood.bit(), 16);
        assert_eq!(Quirk::UpgradeForgivesUnpaidCastle.bit(), 17);
        assert_eq!(Quirk::UnsownFieldLooksSown.bit(), 18);
        assert_eq!(Quirk::LostFieldCutsCropAgain.bit(), 19);
        assert_eq!(Quirk::MergeFreesMercenaryBand.bit(), 20);
        assert_eq!(Quirk::MopUpSoldierStopsAfterKill.bit(), 21);
        assert_eq!(Quirk::MopUpIgnoresOrders.bit(), 22);
        assert_eq!(Quirk::AiRallyOutlivesBattle.bit(), 23);
        assert_eq!(Quirk::BoxWrapsPastLastColumn.bit(), 24);
        assert_eq!(Quirk::BesiegedCastleTakesArmies.bit(), 25);
        assert_eq!(Quirk::SeasonSortieIsNeverAsked.bit(), 26);
        assert_eq!(Quirk::EnginesCannotBeReached.bit(), 27);
        assert_eq!(Quirk::SplitGarrisonIsNotCounted.bit(), 28);
        assert_eq!(Quirk::WagesWaitToBeCounted.bit(), 29);
        assert_eq!(Quirk::EngineMarksOutliveTheSiege.bit(), 33);
        assert_eq!(Quirk::FireWithNoSlotNeverDies.bit(), 34);
        assert_eq!(Quirk::ForecastAtFullStaffing.bit(), 35);
        assert_eq!(Quirk::MobCountsWhereItWas.bit(), 36);
        assert_eq!(Quirk::RealmHealthOverflows.bit(), 37);
        assert_eq!(Quirk::RepairIsBilledAgain.bit(), 38);
        assert_eq!(Quirk::WaitingLetterLosesItsNumber.bit(), 39);
        assert_eq!(Quirk::EarlyTurnEndSpendsTheNext.bit(), 40);
    }

    /// Ablation: `online` returning `self` unchanged.
    #[test]
    fn online_fixes_the_enforced_quirks_and_leaves_the_rest() {
        let online = Quirks::FAITHFUL.online();
        for q in Quirk::ALL {
            assert_eq!(online.is_fixed(*q), q.fixed_online(), "{}", q.name());
        }
        assert!(online.is_fixed(Quirk::SplitShortfallGoesUneaten));
        assert_eq!(Quirks::FIXED.online(), Quirks::FIXED);
        assert_eq!(online.online(), online);
    }

    /// `ALL` is the enum, not a hand-kept copy of it that drifts. Rust cannot
    /// enumerate a plain enum, so this is the closest thing to a proof: every
    /// entry appears once, at its own bit, in bit order.
    #[test]
    fn all_is_every_quirk_once_in_bit_order() {
        for w in Quirk::ALL.windows(2) {
            assert!(w[0].bit() < w[1].bit(), "{} is out of order", w[1].name());
        }
        let mut seen = 0u64;
        for q in Quirk::ALL {
            let bit = 1u64 << q.bit();
            assert_eq!(seen & bit, 0, "{} appears twice", q.name());
            seen |= bit;
        }
        assert_eq!(seen, Quirks::MASK);
    }

    /// **Faithful is zero**, which is the whole reason for the inverted sense.
    #[test]
    fn faithful_is_zero_and_reproduces_everything() {
        assert_eq!(Quirks::FAITHFUL.bits(), 0);
        assert_eq!(Quirks::default(), Quirks::FAITHFUL);
        for q in Quirk::ALL {
            assert!(Quirks::FAITHFUL.reproduces(*q), "{}", q.name());
            assert!(!Quirks::FAITHFUL.is_fixed(*q), "{}", q.name());
        }
    }

    /// A bit no quirk claims cannot be set —
    /// read by an older one, cannot turn on a flag this build does not
    /// understand. It reads as faithful instead, which is the answer that
    /// cannot be wrong.
    #[test]
    fn an_unknown_bit_reads_as_faithful() {
        let smuggled = Quirks::from_bits(u64::MAX);
        assert_eq!(smuggled, Quirks::FIXED);
        assert_eq!(smuggled.bits(), Quirks::MASK);
        // And the top bit specifically,
        // would not use for a very long time.
        assert_eq!(Quirks::from_bits(1 << 63), Quirks::FAITHFUL);
    }

    /// **Every state of the tri-state parent, and every transition between
    /// them.** `docs/decisions.md` C26: a rule can be wrong at 45 of its 51
    /// inputs and stay invisible when the fixture exercises one value.
    #[test]
    fn the_parent_has_three_states_and_every_transition_is_walked() {
        let mut q = Quirks::FAITHFUL;
        assert_eq!(q.group(), Group::AllReproduced);
        assert_eq!(q.tally(), (Quirk::ALL.len(), Quirk::ALL.len()));

        // Parent off: all fixed.
        q.set_all(false);
        assert_eq!(q.group(), Group::AllFixed);
        assert_eq!(q.tally(), (0, Quirk::ALL.len()));
        for k in Quirk::ALL {
            assert!(q.is_fixed(*k), "{}", k.name());
        }

        // Parent back on: all reproduced.
        q.set_all(true);
        assert_eq!(q.group(), Group::AllReproduced);

        // A child changed while the parent is pure makes the parent mixed —
        // for **every** child, not for one sampled one.
        for k in Quirk::ALL {
            let mut q = Quirks::FAITHFUL;
            q.toggle(*k);
            assert_eq!(q.group(), Group::Mixed, "{} alone", k.name());
            assert_eq!(q.tally(), (Quirk::ALL.len() - 1, Quirk::ALL.len()));
            // And back: a lone child restored returns the parent to pure.
            q.toggle(*k);
            assert_eq!(q.group(), Group::AllReproduced, "{} restored", k.name());
        }

        // The same from the other pure end.
        for k in Quirk::ALL {
            let mut q = Quirks::FIXED;
            q.toggle(*k);
            assert_eq!(q.group(), Group::Mixed, "{} alone", k.name());
            q.toggle(*k);
            assert_eq!(q.group(), Group::AllFixed, "{} restored", k.name());
        }

        // Every child changed one at a time from faithful walks the parent
        // through Mixed exactly once and lands on AllFixed — the state a
        // "toggle them one by one" player reaches, which a set_all test does
        // not exercise at all.
        let mut q = Quirks::FAITHFUL;
        for (i, k) in Quirk::ALL.iter().enumerate() {
            q.set_reproduced(*k, false);
            let expected = if i + 1 == Quirk::ALL.len() { Group::AllFixed } else { Group::Mixed };
            assert_eq!(q.group(), expected, "after {}", k.name());
        }
        // …and all the way back.
        for (i, k) in Quirk::ALL.iter().enumerate() {
            q.set_reproduced(*k, true);
            let expected =
                if i + 1 == Quirk::ALL.len() { Group::AllReproduced } else { Group::Mixed };
            assert_eq!(q.group(), expected, "after restoring {}", k.name());
        }
    }

    /// `set_reproduced` is idempotent and `toggle` is its own inverse. Both
    /// are what a double click and a stuck key produce.
    #[test]
    fn setting_twice_is_setting_once() {
        let mut q = Quirks::FAITHFUL;
        for k in Quirk::ALL {
            q.set_reproduced(*k, false);
            let once = q;
            q.set_reproduced(*k, false);
            assert_eq!(q, once, "{}", k.name());
        }
        assert_eq!(q, Quirks::FIXED);
    }

    #[test]
    fn every_quirk_names_a_catalogue_entry_and_they_are_distinct() {
        let mut seen: Vec<&str> = Vec::new();
        for q in Quirk::ALL {
            let e = q.entry();
            assert!(e.starts_with('B'), "{} names {e}", q.name());
            assert!(!seen.contains(&e), "two quirks claim {e}");
            seen.push(e);
            assert!(!q.summary().is_empty(), "{} has no summary", q.name());
        }
    }
}

