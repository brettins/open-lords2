#![allow(unused_imports)]

mod operations;
pub use operations::*;
mod targeting;
pub use targeting::*;
mod movement;
pub use movement::*;

use super::*;
use super::wants::*;
use super::muster::*;
use super::raid::*;
use super::aim::*;
use crate::county::{County, MAX_COUNTIES};
use crate::kingdom::Kingdom;
use crate::levy::{self, LevyBasket, Muster};
use crate::map::{flags, CampaignMap, MAP_DIM};
use crate::math::pct;
use crate::realm::{Realm, MAX_REALMS};
use crate::tables::Tables;
use crate::unit::{TroopType, UnitKind, Units};


#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ArmyReport {
    pub garrisons_raised: Vec<usize>,
    pub frontier_raised: Vec<usize>,
    pub evacuations: Vec<Evacuation>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MoveReport {
    pub marching: Vec<usize>,
    /// `FUN_00437535`'s `Battle_BeginFromCampaign` (`0x004A7158`), from `FUN_004A60B9`: returned
    /// for `l2_game::turn::raise_sorties`, CNEW-garrison-lifecycle.
    pub sorties: Vec<crate::units_tick::Encounter>,
    pub disbanded: Vec<usize>,
}

