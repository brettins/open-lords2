//! C444: what a saved word says about the plain bugs.
use super::*;

const PLAIN: Quirk = Quirk::DeadArcherKeepsShooting;
const PLAY: Quirk = Quirk::HarvestIgnoresLabourCap;

/// Ablation: drop `all` from `to_wire`, or either `^` with `PLAIN.bits`.
#[test]
fn every_choice_reads_back_as_written() {
    let mut sets = vec![Quirks::FAITHFUL, Quirks::PLAIN, Quirks::FIXED, Quirks::FAITHFUL.online()];
    for q in Quirk::ALL {
        for mut s in [Quirks::FAITHFUL, Quirks::PLAIN] {
            s.toggle(*q);
            sets.push(s);
        }
    }
    for s in sets {
        assert_eq!(Quirks::from_wire(s.to_wire()), s, "{:#x}", s.bits());
    }
}

/// Ablation: `Quirks::from_bits(wire)` in `from_wire`'s first arm.
#[test]
fn a_save_from_before_gets_the_plain_fixes_and_keeps_its_own() {
    assert_eq!(Quirks::from_wire(0), Quirks::PLAIN);
    let old = Quirks::from_wire(1 << PLAY.bit());
    assert!(old.is_fixed(PLAY) && old.is_fixed(PLAIN));
}

/// Ablation: drop the `KEEPS_ALL` arm of `from_wire`, or write a plain bug's bit as it is.
#[test]
fn a_fix_added_later_reaches_a_save_unless_it_keeps_every_bug() {
    // The word a build that did not know `PLAIN`'s switch writes: its bit is 0.
    let unknown = !(1u64 << PLAIN.bit());
    assert!(Quirks::from_wire(Quirks::PLAIN.to_wire() & unknown).is_fixed(PLAIN));
    assert!(Quirks::from_wire(Quirks::FAITHFUL.to_wire() & unknown).reproduces(PLAIN));
    assert!(Quirks::from_wire(Quirks::FAITHFUL.online().to_wire() & unknown).reproduces(PLAIN));
}
