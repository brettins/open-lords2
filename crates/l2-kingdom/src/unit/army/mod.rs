mod unit_impl;
mod units_impl;
mod wages;
pub use wages::*;
mod starvation;
pub use starvation::*;
mod combine_part;
pub use combine_part::*;
mod destroy_part;
pub use destroy_part::*;

use super::*;


pub const STRENGTH_SCORE_BONUS: i32 = 20;
