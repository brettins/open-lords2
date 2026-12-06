#![allow(unused_imports)]
use super::*;
use super::logic::*;
use tests::*;
use l2_sim::runner::{BattleRunner, Conclusion, Formation};
use l2_sim::terrain::DIM;
use crate::input::Rect;

pub(crate) fn group_slot(digit: u8) -> Option<usize> {
    if (b'1'..=b'9').contains(&digit) {
        Some((digit - b'1') as usize)
    } else {
        None
    }
}


