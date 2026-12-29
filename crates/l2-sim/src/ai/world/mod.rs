mod methods;
pub(crate) use methods::*;

use super::*;
use crate::figure::Figure;
use crate::unit::Units;

pub struct World<'a> {
    pub units: &'a mut Units,
    pub figures: &'a mut [Figure],
    pub positions: &'a [(u8, u8)],
    pub field: &'a AiField,
    pub ai: &'a mut Ai,
}



