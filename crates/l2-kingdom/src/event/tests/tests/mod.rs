mod deck;
mod happiness_row;
mod stream;

use super::*;

const Q: Quirks = Quirks::FAITHFUL;

const T: &Tables = &Tables::DEFAULT;

fn county(owner: u8) -> County {
    let mut c = County::new();
    c.owner = owner;
    c
}
