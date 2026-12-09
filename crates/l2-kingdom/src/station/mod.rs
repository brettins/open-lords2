//! The castle link, unit `+0x198` and county `+0x1BC`: `Army_GarrisonApply` (`0x004A79A3`)
//! writes both in one block, and only `FUN_00437535` (`0x00437535`) and `Army_Destroy`
//! (`0x004AA039`) clear them [V]. CNEW-garrison-lifecycle: this module is their one writer, and `tests.rs` fails
//! on any other.

mod garrison;
pub use garrison::*;
#[cfg(test)]
mod tests;

use crate::county::{County, MAX_COUNTIES};
use crate::unit::{UnitKind, Units};

/// Unit `+0x198`: the county whose castle holds this army, or 0.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Posting {
    garrison: u8,
}

impl Posting {
    pub fn garrison_county(&self) -> u8 {
        self.garrison
    }

    /// The save codec's door, CNEW-garrison-lifecycle; `check` runs on the decoded whole.
    pub(crate) fn from_raw(garrison: u8) -> Posting {
        Posting { garrison }
    }
}

/// County `+0x1BC`: the slot of the army garrisoning this castle, or 0.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Keep {
    unit: usize,
}

impl Keep {
    pub fn unit(&self) -> usize {
        self.unit
    }

    /// The save codec's door, CNEW-garrison-lifecycle; `check` runs on the decoded whole.
    pub(crate) fn from_raw(unit: usize) -> Keep {
        Keep { unit }
    }
}

/// An army with `+0x198` set: the garrisoned panel table `0x004DC5A8` hands only this to
/// `FUN_00437535` (`0x00437535`) [V]. CNEW-garrison-lifecycle: used in the statement that takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Garrison {
    unit: usize,
    county: u8,
}

impl Garrison {
    pub fn unit(self) -> usize {
        self.unit
    }

    pub fn county(self) -> u8 {
        self.county
    }
}

/// An army with `+0x198` 0: the field table `0x004DC560` is the only one holding
/// `Panel_MoveButton` (`0x004371CE`) [V]. CNEW-garrison-lifecycle: used in the statement that takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldArmy {
    unit: usize,
}

impl FieldArmy {
    pub fn unit(self) -> usize {
        self.unit
    }
}

/// CNEW-garrison-lifecycle: the ways a loaded or built state breaks the `+0x198`/`+0x1BC` pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StationError {
    /// A `+0x198` posting or a `+0x1BC` keep names an empty slot.
    Missing { unit: usize },
    /// `+0x198` or `+0x1BC` names a unit whose kind is not 1.
    NotAnArmy { unit: usize },
    /// `+0x1BC` names a unit whose `+0x198` is another county.
    KeepDisagrees { county: u8, unit: usize },
    /// `+0x198` names a county whose `+0x1BC` names another unit.
    Unnamed { unit: usize, county: u8 },
    /// Two units carry one county in `+0x198`.
    TwoGarrisons { county: u8, first: usize, second: usize },
    /// `Army_GarrisonApply` (`0x004A79A3`) writes `+0x1C = 0`; this one has a path. `+0x14C` is not
    /// tested: `Army_Split` (`0x00437FD7`) writes 2 on a garrisoned parent [V].
    GarrisonOnTheMove { unit: usize },
}

impl std::fmt::Display for StationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            StationError::Missing { unit } => {
                write!(f, "a castle link names unit {unit}, which does not exist")
            }
            StationError::NotAnArmy { unit } => {
                write!(f, "a castle link names unit {unit}, which is not an army")
            }
            StationError::KeepDisagrees { county, unit } => {
                write!(f, "county {county}'s castle names army {unit}, which garrisons another castle")
            }
            StationError::Unnamed { unit, county } => {
                write!(f, "army {unit} garrisons county {county}, whose castle does not name it")
            }
            StationError::TwoGarrisons { county, first, second } => {
                write!(f, "armies {first} and {second} both garrison county {county}")
            }
            StationError::GarrisonOnTheMove { unit } => {
                write!(f, "army {unit} garrisons a castle and has a march path")
            }
        }
    }
}

impl std::error::Error for StationError {}

pub fn garrison(units: &Units, unit: usize) -> Option<Garrison> {
    let u = units.get(unit).filter(|u| u.kind == UnitKind::Army && u.posting.garrison != 0)?;
    Some(Garrison { unit, county: u.posting.garrison })
}

/// County `+0x1BC`, through the army it names.
pub fn garrison_of(counties: &[County; MAX_COUNTIES], units: &Units, county: u8) -> Option<Garrison> {
    let unit = counties.get(county as usize)?.keep.unit;
    garrison(units, unit).filter(|g| g.county == county)
}

pub fn field_army(units: &Units, unit: usize) -> Option<FieldArmy> {
    units.get(unit).filter(|u| u.kind == UnitKind::Army && u.posting.garrison == 0)?;
    Some(FieldArmy { unit })
}

/// CNEW-garrison-lifecycle: the door for a loaded or built state. Writes each `+0x198`, derives every `+0x1BC` from
/// them, and refuses a pair `Army_GarrisonApply` (`0x004A79A3`) could not have written.
pub fn restore(
    counties: &mut [County; MAX_COUNTIES],
    units: &mut Units,
    garrisons: &[(usize, u8)],
) -> Result<(), StationError> {
    for &(unit, county) in garrisons {
        units.get_mut(unit).ok_or(StationError::Missing { unit })?.posting = Posting { garrison: county };
    }
    for c in counties.iter_mut().skip(1) {
        c.keep = Keep::default();
    }
    for (id, u) in units.iter() {
        let county = u.posting.garrison;
        let Some(c) = counties.get_mut(county as usize).filter(|_| county != 0) else { continue };
        if c.keep.unit != 0 {
            return Err(StationError::TwoGarrisons { county, first: c.keep.unit, second: id });
        }
        c.keep = Keep { unit: id };
    }
    check(counties, units)
}

/// CNEW-garrison-lifecycle: both directions of the pair, and `0x004A79A3`'s `+0x1C = 0`.
pub(crate) fn check(counties: &[County; MAX_COUNTIES], units: &Units) -> Result<(), StationError> {
    for (id, c) in counties.iter().enumerate().skip(1) {
        let unit = c.keep.unit;
        if unit == 0 {
            continue;
        }
        let u = units.get(unit).ok_or(StationError::Missing { unit })?;
        if u.kind != UnitKind::Army {
            return Err(StationError::NotAnArmy { unit });
        }
        if u.posting.garrison as usize != id {
            return Err(StationError::KeepDisagrees { county: id as u8, unit });
        }
    }
    for (id, u) in units.iter() {
        let county = u.posting.garrison;
        if county == 0 {
            continue;
        }
        if u.kind != UnitKind::Army {
            return Err(StationError::NotAnArmy { unit: id });
        }
        if counties.get(county as usize).map(|c| c.keep.unit) != Some(id) {
            return Err(StationError::Unnamed { unit: id, county });
        }
        if !u.path.is_empty() {
            return Err(StationError::GarrisonOnTheMove { unit: id });
        }
    }
    Ok(())
}
