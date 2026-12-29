mod dirty;
mod grain_and_cattle;
mod industry_and_building;
mod smithy_efficiency;

use super::*;
use l2_game::game::Assets;
use l2_game::scenario;
use l2_kingdom::tables::{
    Commodity, Tables, JOB_CASTLE_BUILDING, JOB_CATTLE_FARMING,
    JOB_FIELD_RECLAMATION, JOB_GRAIN_FARMING, JOB_IRON_MINING,
};
use l2_mods::Platform;



const JOB_BLACKSMITH: usize = 7;
const ARMOUR: usize = 5;
/// `DAT_004D29C8[5]` — group 8's singular index for armour, whose plural at 29
/// is *"Armour"* again.
const ARMOUR_NOUN: usize = l2_game::shell::noun::ARMOUR;

