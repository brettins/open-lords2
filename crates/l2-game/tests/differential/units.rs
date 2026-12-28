//! `g_units` slot by slot, a dead slot read as 0. Not compared yet: the path, destination,
//! troop types, morale, engine records and mission.

use l2_formats::save::Unit as SavedUnit;
use l2_kingdom::unit::{Unit, Units};

use crate::fields::Kind;

pub struct UnitField {
    pub path: &'static str,
    pub kind: Kind,
    ours: fn(&Unit) -> i64,
    theirs: fn(&SavedUnit) -> i64,
}

impl UnitField {
    pub fn ours(&self, units: &Units, slot: usize) -> i64 {
        units.get(slot).map_or(0, self.ours)
    }

    /// `SavedUnit::is_live`: `+0x00` and `+0x08` both non-zero.
    pub fn theirs(&self, unit: &SavedUnit) -> i64 {
        if unit.is_live() {
            (self.theirs)(unit)
        } else {
            0
        }
    }
}

#[rustfmt::skip]
pub const UNIT_FIELDS: &[UnitField] = &[
    UnitField { path: "unit.alive", kind: Kind::Simulated, ours: |_| 1, theirs: |_| 1 },
    UnitField { path: "unit.owner", kind: Kind::Simulated, ours: |u| u.owner as i64, theirs: |u| u.owner as i64 },
    UnitField { path: "unit.kind", kind: Kind::Simulated, ours: |u| u.kind as i64, theirs: |u| u.kind as i64 },
    UnitField { path: "unit.x", kind: Kind::Simulated, ours: |u| u.x as i64, theirs: |u| u.x as i64 },
    UnitField { path: "unit.y", kind: Kind::Simulated, ours: |u| u.y as i64, theirs: |u| u.y as i64 },
    UnitField { path: "unit.county", kind: Kind::Simulated, ours: |u| u.county as i64, theirs: |u| u.county as i64 },
    UnitField { path: "unit.men", kind: Kind::Simulated, ours: |u| u.men as i64, theirs: |u| u.men as i64 },
    UnitField { path: "unit.starvation", kind: Kind::Simulated, ours: |u| u.starvation as i64, theirs: |u| u.starvation as i64 },
    UnitField { path: "unit.wages", kind: Kind::Simulated, ours: |u| u.wages as i64, theirs: |u| u.wages as i64 },
    UnitField { path: "unit.garrison_county", kind: Kind::Simulated, ours: |u| u.garrison_county() as i64, theirs: |u| u.garrison_county as i64 },
    UnitField { path: "unit.besieging_county", kind: Kind::Simulated, ours: |u| u.besieging_county as i64, theirs: |u| u.besieging_county as i64 },
    UnitField { path: "unit.besieged_by", kind: Kind::Simulated, ours: |u| u.besieged_by as i64, theirs: |u| u.besieged_by as i64 },
    UnitField { path: "unit.siege_seasons_left", kind: Kind::Simulated, ours: |u| u.siege_seasons_left as i64, theirs: |u| u.siege_seasons_left as i64 },
];

/// The slots worth a row: live before, live after, or live in ours. A slot empty in all three
/// would agree for free.
pub fn slots(before: &[SavedUnit], after: &[SavedUnit], ours: &Units) -> Vec<usize> {
    (1..after.len())
        .filter(|&i| before[i].is_live() || after[i].is_live() || ours.get(i).is_some())
        .collect()
}
