mod setup;
mod passes;
mod seasonal;
mod holdings;
#[cfg(test)]
mod castle_tests;

#[cfg(test)]
use super::*;

#[cfg(test)]
use crate::industry;
#[cfg(test)]
use crate::realm::Realm;
#[cfg(test)]
use crate::report::SeasonReport;
