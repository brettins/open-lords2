mod operations;
mod targeting;
pub use targeting::*;
mod movement;

use super::*;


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
    /// for `l2_game::turn::raise_sorties`, C311.
    pub sorties: Vec<crate::units_tick::Encounter>,
    pub disbanded: Vec<usize>,
}
