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
    assert_eq!(Quirk::AutocalcRevivesTheDead.bit(), 42);
    assert_eq!(Quirk::AutocalcIgnoresTheBattle.bit(), 43);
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
